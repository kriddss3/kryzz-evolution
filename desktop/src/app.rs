use crate::{
    bridge::{Action, Cli, Phase, Result, Snapshot},
    catalog::{valid_slug, Route},
    paint::Signal,
    Options,
};
use eframe::egui::*;
use std::{
    fs::File,
    path::PathBuf,
    sync::{
        atomic::{AtomicU8, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Projects,
    Sessions,
    Knowledge,
    Skills,
    Evaluations,
    Providers,
    Settings,
    Audit,
    Receipts,
    Agents,
}
impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Self::Projects => "Projects",
            Self::Sessions => "Sessions",
            Self::Knowledge => "Knowledge",
            Self::Skills => "Skills",
            Self::Evaluations => "Evaluations",
            Self::Providers => "Providers",
            Self::Settings => "Settings",
            Self::Audit => "Audit log",
            Self::Receipts => "Receipts",
            Self::Agents => "Agent control",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    Decision,
    Rollback,
    Resume,
    Menu,
    Snapshot,
}

enum Event {
    Agents(
        Arc<AtomicU8>,
        std::result::Result<Vec<crate::graph::Agent>, &'static str>,
    ),
    Recovered(Box<Snapshot>, String),
    Prerequisite(Phase),
    Phase(Phase),
    Paused,
    Done(Box<Result<Snapshot>>),
    Stopped(Result<()>),
}

// Intentionally not registered on the offline rust.1 CLI. Only a trusted
// supervisor may provide this dedicated, time-bounded pipe. Never parse
// arbitrary CLI stdout, local files, model responses or provider settings.
#[allow(
    dead_code,
    reason = "The reviewed offline preview has no native engine pipe yet."
)]
fn follow_engine(
    mut pipe: impl std::io::BufRead,
    run: &str,
    launch: &Arc<AtomicU8>,
    tx: &Sender<Event>,
    ctx: &Context,
) -> Result<()> {
    let mut stream = crate::native_events::NativeEvents::new(run)?;
    loop {
        if launch.load(Ordering::Acquire) == 2 {
            return Err("Cancelled native stream.".into());
        }
        let (snapshot, error) = match stream.read_next(&mut pipe) {
            Ok(true) => (Ok(stream.agents()), None),
            Ok(false) => return Ok(()),
            Err(e) => (Err(e), Some(e)),
        };
        tx.send(Event::Agents(launch.clone(), snapshot))
            .map_err(|_| "Window closed.")?;
        ctx.request_repaint();
        if let Some(e) = error {
            return Err(e.into());
        }
    }
}

pub struct Workbench {
    studio: crate::studio::Studio,
    demo: bool,
    captures: Option<PathBuf>,
    shot_number: usize,
    pub cli: Cli,
    pub cores: crate::runtime::Cores,
    pub data: Snapshot,
    pub page: Page,
    pub dialog: Option<Dialog>,
    pub signal: Signal,
    pub library: crate::skill_ui::LibraryView,
    pub reduced: bool,
    pub busy: bool,
    pub stopping: bool,
    pub blocked: Option<String>,
    pub notice: Option<String>,
    pub project_input: String,
    pub projects: Vec<String>,
    pub branch: Option<String>,
    pub command: String,
    pub focus_command: bool,
    pub code_open: bool,
    pub lesson_open: bool,
    pub route: Route,
    pub route_mode: bool,
    pub receipt: usize,
    pub source_rows: Vec<crate::diff::Line>,
    pub show_counts: bool,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    control: Arc<AtomicU8>,
    capture: Option<PathBuf>,
    pending: Option<Action>,
    requested_size: Option<Vec2>,
    opened: std::time::Instant,
    pause_confirmed: bool,
}

impl Workbench {
    pub(super) fn new(o: Options, ctx: &Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let load = o.demo && o.project.is_some();
        let studio = crate::studio::Studio::new(&o);
        let cores = crate::runtime::Cores::from_options(&o);
        let cli = cores.select(
            cores.primary,
            if o.demo {
                o.project.unwrap_or_else(|| "retry-lab".into())
            } else if o.project.as_deref() == Some("retry-lab") {
                "retry-demo".into()
            } else {
                "retry-lab".into()
            },
        );
        let mut app = Self {
            studio,
            demo: o.demo,
            captures: o.captures,
            shot_number: 0,
            projects: if o.demo { cli.projects() } else { Vec::new() },
            branch: if o.demo { cli.branch() } else { None },
            library: crate::skill_ui::LibraryView::new(&cli),
            cores,
            cli,
            data: Snapshot::default(),
            page: Page::Sessions,
            dialog: None,
            signal: Signal::default(),
            reduced: o.reduced,
            busy: false,
            stopping: false,
            blocked: None,
            notice: None,
            project_input: String::new(),
            command: String::new(),
            focus_command: false,
            code_open: true,
            lesson_open: false,
            route: Route::from(&serde_json::Value::Null, 0),
            route_mode: false,
            receipt: 0,
            source_rows: crate::diff::plain(),
            show_counts: true,
            tx,
            rx,
            control: Arc::new(AtomicU8::new(0)),
            capture: o.capture,
            pending: None,
            opened: std::time::Instant::now(),
            pause_confirmed: false,
            requested_size: if o.compact {
                Some(vec2(980., 700.))
            } else if o.wide {
                Some(vec2(1320., 826.))
            } else {
                None
            },
        };
        if load {
            app.launch(Action::Load, ctx)
        }
        if o.skills && o.demo {
            app.visit(Page::Skills);
        }
        app
    }

    pub fn idle(&self) -> bool {
        !self.busy && !self.stopping
    }
    pub fn paused(&self) -> bool {
        self.busy && self.control.load(Ordering::Acquire) == 1
    }
    pub fn waiting(&self) -> bool {
        self.paused() && self.pause_confirmed
    }
    pub fn can_pause(&self) -> bool {
        matches!(self.pending, Some(Action::Run))
            && self.signal.active != Some(Phase::Verify)
            && !self.stopping
    }
    pub fn pause(&self) {
        if self.can_pause() {
            self.control
                .store(if self.paused() { 0 } else { 1 }, Ordering::Release)
        }
    }

    pub fn visit(&mut self, p: Page) {
        if p == Page::Skills {
            self.library.visit();
        }
        self.page = p;
        self.dialog = None;
        self.notice = None;
        if p == Page::Projects {
            self.projects = self.cli.projects()
        }
        if p == Page::Sessions {
            self.route_mode = false
        }
        if p == Page::Providers {
            self.route_mode = true
        }
    }

    pub fn role(&mut self, i: usize) {
        self.route = Route::from(&self.data.routes, i);
        self.visit(Page::Providers)
    }

    pub fn switch_core(&mut self, kind: crate::runtime::Core) {
        if !self.idle() || kind == self.cli.core() || self.library.working() {
            return;
        }
        let cli = self.cores.select(kind, self.cli.project.clone());
        self.data = Snapshot::default();
        self.signal = Signal::default();
        self.library = crate::skill_ui::LibraryView::new(&cli);
        self.projects = cli.projects();
        self.branch = cli.branch();
        self.cli = cli;
        self.route = Route::from(&serde_json::Value::Null, 0);
        self.route_mode = false;
        self.receipt = 0;
        self.pending = None;
        self.project_input.clear();
        self.blocked = None;
        self.notice = None;
        self.dialog = None;
    }

    pub fn select(&mut self, name: String, ctx: &Context) {
        if !self.idle() {
            return;
        }
        if self.library.working() {
            return;
        }
        if !valid_slug(&name) {
            self.blocked=Some("Use 1–48 lowercase letters, digits, dots, hyphens or underscores. Start with a letter or number.".into());
            return;
        }
        self.library.switch(&name);
        self.cli.project = name;
        self.data = Snapshot::default();
        self.signal = Signal::default();
        self.project_input.clear();
        self.visit(Page::Sessions);
        self.launch(Action::Load, ctx)
    }

    pub fn launch(&mut self, job: Action, ctx: &Context) {
        if !self.idle() {
            return;
        }
        self.notice = None;
        self.blocked = None;
        self.dialog = None;
        // Clear children between run identities. A synthetic preview can
        // never share slots, status or timers with an actual invocation.
        self.signal.graph = Default::default();
        self.busy = true;
        self.pause_confirmed = false;
        self.pending = Some(job.clone());
        self.control = Arc::new(AtomicU8::new(0));
        let (tx, ctx, cli, control) = (
            self.tx.clone(),
            ctx.clone(),
            self.cli.clone(),
            self.control.clone(),
        );
        thread::spawn(move || {
            let reload_on_error = !matches!(job, Action::Load);
            let result = cli.execute(job, |phase| {
                tx.send(Event::Prerequisite(phase))
                    .map_err(|_| "Window closed.")?;
                ctx.request_repaint();
                let mut announced = false;
                loop {
                    match control.load(Ordering::Acquire) {
                        1 => {
                            if !announced {
                                tx.send(Event::Paused).map_err(|_| "Window closed.")?;
                                ctx.request_repaint();
                                announced = true;
                            }
                            thread::sleep(Duration::from_millis(30))
                        }
                        2 => return Err("Stop requested. Reload to inspect the project.".into()),
                        _ => break,
                    }
                }
                tx.send(Event::Phase(phase)).map_err(|_| "Window closed.")?;
                ctx.request_repaint();
                Ok(())
            });
            if let Err(msg) = &result {
                if reload_on_error
                    && cli.projects().contains(&cli.project)
                    && control.load(Ordering::Acquire) != 2
                {
                    if let Ok(s) = cli.execute(Action::Load, |_| Ok(())) {
                        let _ = tx.send(Event::Recovered(Box::new(s), msg.clone()));
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            let _ = tx.send(Event::Done(Box::new(result)));
            ctx.request_repaint();
        });
    }

    pub fn stop(&mut self, ctx: &Context) {
        if self.stopping || self.data.stopped() || (!self.busy && !self.data.loaded()) {
            return;
        }
        self.stopping = true;
        self.signal.graph = Default::default();
        self.control.store(2, Ordering::Release);
        let (tx, ctx, cli) = (self.tx.clone(), ctx.clone(), self.cli.clone());
        thread::spawn(move || {
            let _ = tx.send(Event::Stopped(cli.stop()));
            ctx.request_repaint();
        });
    }

    fn receive(&mut self, ctx: &Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Agents(launch, update) => {
                    if !self.cli.is_native()
                        || !self.busy
                        || self.stopping
                        || !Arc::ptr_eq(&launch, &self.control)
                    {
                        continue;
                    }
                    match update {
                        Ok(agents) => {
                            if self.signal.graph.synthetic {
                                self.signal.graph = Default::default();
                            }
                            self.signal.graph.reconcile(
                                agents,
                                std::time::Instant::now(),
                                self.reduced,
                            )
                        }
                        Err(message) => {
                            self.signal.graph = Default::default();
                            self.notice = Some(message.into());
                        }
                    }
                }
                Event::Recovered(s, msg) => {
                    self.signal
                        .blocked(self.reduced, self.stopping || s.stopped());
                    self.busy = false;
                    self.pending = None;
                    self.data = *s;
                    self.route = Route::from(&self.data.routes, self.route.role);
                    self.blocked = Some(msg);
                    self.projects = self.cli.projects();
                }
                Event::Paused => self.pause_confirmed = true,
                Event::Prerequisite(phase) => self.signal.prerequisite(phase, self.reduced),
                Event::Phase(phase) => {
                    self.pause_confirmed = false;
                    self.signal.start(phase, self.reduced)
                }
                Event::Done(result) => {
                    self.busy = false;
                    let job = self.pending.take();
                    match *result {
                        Ok(s) => {
                            self.signal.settle(&s, self.reduced);
                            self.data = s;
                            if self.data.state() == "eligible" {
                                self.signal.last = Some(Phase::Verify)
                            }
                            self.route = Route::from(&self.data.routes, self.route.role);
                            self.projects = self.cli.projects();
                            if matches!(job, Some(Action::Save(_))) {
                                self.notice =
                                    Some("Route saved locally. No provider was contacted.".into())
                            }
                            if matches!(job, Some(Action::Rollback(_))) {
                                self.notice =
                                    Some("Lesson disabled. Replay to check the baseline.".into())
                            }
                            if self.data.run.is_object() && self.data.rows.is_none() {
                                self.blocked=Some("Patch missing or hash mismatch. Only the bundled source is shown.".into())
                            }
                        }
                        Err(msg) => {
                            // Any partial write, including approval followed by a failed replay,
                            // requires a fresh status read before another decision is possible.
                            self.signal.blocked(
                                self.reduced,
                                self.stopping || self.control.load(Ordering::Acquire) == 2,
                            );
                            self.data = Snapshot::default();
                            self.blocked = Some(msg);
                            self.projects = self.cli.projects();
                        }
                    }
                    if self.page == Page::Skills {
                        self.library.visit();
                    }
                    if !self.stopping && self.control.load(Ordering::Acquire) == 2 {
                        self.launch(Action::Load, ctx)
                    }
                }
                Event::Stopped(r) => {
                    self.stopping = false;
                    match r {
                        Ok(()) if !self.busy => self.launch(Action::Load, ctx),
                        Err(e) => {
                            self.control.store(0, Ordering::Release);
                            self.blocked = Some(e);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    pub fn primary(&self) -> &'static str {
        if self.stopping {
            return "Stopping";
        }
        if self.paused() {
            return "Paused";
        }
        if self.busy {
            return self.signal.active.map(Phase::title).unwrap_or("Reading");
        }
        if self.data.stopped() {
            return "Resume";
        }
        if !self.data.loaded()
            && (self.projects.contains(&self.cli.project) || self.blocked.is_some())
        {
            return "Reload";
        }
        match self.data.state() {
            "idle" => "Run offline",
            "eligible" => "Review",
            "evaluating" | "proposed" => "Inspect",
            _ => "Replay",
        }
    }
    pub fn run_primary(&mut self, ctx: &Context) {
        if !self.idle() {
            return;
        }
        match self.primary() {
            "Resume" => self.dialog = Some(Dialog::Resume),
            "Reload" => self.launch(Action::Load, ctx),
            "Review" => self.dialog = Some(Dialog::Decision),
            "Inspect" => self.visit(Page::Evaluations),
            "Replay" => self.launch(Action::Replay, ctx),
            _ => self.launch(Action::Run, ctx),
        }
    }

    pub fn command(&mut self, ctx: &Context) {
        let input = std::mem::take(&mut self.command);
        self.notice = None;
        match input.trim().trim_start_matches('/').to_lowercase().as_str() {
            "" | "help" | "?" => self.dialog = Some(Dialog::Menu),
            "run" => self.run_primary(ctx),
            "replay" if self.data.loaded() && !self.data.stopped() => {
                self.launch(Action::Replay, ctx)
            }
            "status" | "reload" => self.launch(Action::Load, ctx),
            "diff" => {
                self.visit(Page::Sessions);
                self.code_open = true;
            }
            "inspect" => self.visit(Page::Receipts),
            "projects" => self.visit(Page::Projects),
            "knowledge" => self.visit(Page::Knowledge),
            "skills" | "library" => self.visit(Page::Skills),
            "providers" => self.visit(Page::Providers),
            "verify" | "checks" => self.visit(Page::Evaluations),
            "settings" => self.visit(Page::Settings),
            "stop" => self.stop(ctx),
            "resume" if self.data.stopped() => self.dialog = Some(Dialog::Resume),
            "pause" if self.can_pause() => self.pause(),
            "reject" if matches!(self.data.state(), "proposed" | "evaluating") => {
                self.dialog = Some(Dialog::Decision)
            }
            "approve" | "reject" if self.data.state() == "eligible" => {
                self.dialog = Some(Dialog::Decision)
            }
            "rollback" if self.data.active() => self.dialog = Some(Dialog::Rollback),
            _ => self.notice = Some("Action unavailable. Use /help for local actions.".into()),
        }
    }

    fn shortcuts(&mut self, ctx: &Context) {
        if self.captures.is_some() && ctx.input(|i| i.key_pressed(Key::F10)) {
            self.shot_number += 1;
            self.capture = self
                .captures
                .as_ref()
                .map(|p| p.join(format!("capture-{:02}.png", self.shot_number)));
        }
        if self.capture.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F10)) {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
        }
        if !self.demo || self.dialog.is_some() || self.library.modal_open() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.visit(Page::Sessions);
            self.focus_command = true;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            self.dialog = Some(Dialog::Menu)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::R)) {
            self.launch(Action::Load, ctx)
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.visit(Page::Sessions)
        }
    }

    fn screenshot(&mut self, ctx: &Context) {
        if self.capture.is_none() {
            return;
        }
        let frame = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let EventScreenshot::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let (Some(frame), Some(path)) = (frame, self.capture.as_ref()) {
            let write = || -> std::result::Result<(), Box<dyn std::error::Error>> {
                let file = File::create_new(path)?;
                let mut enc = png::Encoder::new(file, frame.width() as u32, frame.height() as u32);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                let bytes: Vec<_> = frame.pixels.iter().flat_map(|c| c.to_array()).collect();
                enc.write_header()?.write_image_data(&bytes)?;
                Ok(())
            };
            match write() {
                Ok(()) => self.capture = None,
                Err(_) => {
                    self.blocked = Some("Screenshot could not be written to a new PNG.".into())
                }
            }
        }
    }
}

use eframe::egui::Event as EventScreenshot;
impl eframe::App for Workbench {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(size) = self.requested_size {
            // Some window managers apply their own default geometry just after mapping.
            let after = Duration::from_millis(350);
            if self.opened.elapsed() >= after {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                self.requested_size = None;
            } else {
                ctx.request_repaint_after(after.saturating_sub(self.opened.elapsed()))
            }
        }
        self.receive(ctx);
        self.library.receive();
        if !self.idle() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.notice=Some("A local operation is running. Wait for it to finish or use Stop, then close the window.".into());
        }
        self.shortcuts(ctx);
        self.screenshot(ctx);
        ctx.style_mut(|s| s.animation_time = if self.reduced { 0. } else { 0.10 });
        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                if self.demo {
                    let r = ui.max_rect();
                    let header = crate::paint::rect(r.left(), r.top(), r.width(), 34.);
                    crate::paint::left(
                        ui,
                        header.shrink2(vec2(14., 0.)),
                        "OFFLINE DEMO   /   RETRY POLICY",
                        13.,
                        crate::paint::SUB,
                    );
                    if crate::paint::button(
                        ui,
                        crate::paint::rect(r.right() - 172., r.top() + 3., 164., 28.),
                        "leave-demo",
                        "Back to project",
                        self.idle() && !self.library.working(),
                        false,
                    ) {
                        self.demo = false;
                    }
                    crate::paint::rule(ui, r.left(), r.right(), header.bottom());
                    let mut main = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
                        pos2(r.left(), header.bottom() + 1.),
                        r.max,
                    )));
                    self.workspace(&mut main);
                } else {
                    self.demo = self.studio.ui(ui, &mut self.reduced);
                    if self.demo {
                        self.projects = self.cli.projects();
                        self.branch = self.cli.branch();
                        self.library.offer = false;
                    }
                }
            });
        if self.demo {
            self.modal(ctx)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style;
    use serde_json::json;

    #[test]
    fn future_engine_boundary_rejects_stale_and_partial_streams() {
        let ctx = Context::default();
        let mut app = Workbench::new(
            Options {
                core: Some(crate::runtime::Core::Rust),
                reduced: true,
                ..Default::default()
            },
            &ctx,
        );
        app.busy = true;
        let id = "r-0123456789";
        let line = |seq: u32, payload: serde_json::Value| {
            format!(
                "{}\n",
                json!({
                    "source":"kryzz.engine.v1","run_id":id,"seq":seq,"agent_id":"N01",
                    "engine":"native_opencode","payload":payload
                })
            )
        };
        let start = line(1, json!({"event":"started","role":"critic"}));
        let finish = line(2, json!({"event":"finished","outcome":"failed"}));
        let synthetic = start.clone() + &finish;
        let old = Arc::new(AtomicU8::new(0));
        follow_engine(synthetic.as_bytes(), id, &old, &app.tx, &ctx).unwrap();
        app.receive(&ctx);
        let now = std::time::Instant::now();
        assert!(app.signal.graph.frame(now, true).children.is_empty());
        follow_engine(synthetic.as_bytes(), id, &app.control, &app.tx, &ctx).unwrap();
        app.receive(&ctx);
        let nodes = app.signal.graph.frame(now, true).children;
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].parent, Phase::Critique);
        assert_eq!(
            nodes[0].status.state,
            crate::graph::State::Failed(crate::graph::Failure::Agent)
        );
        assert!(!app.data.loaded() && !app.data.active());
        assert!(follow_engine(start.as_bytes(), id, &app.control, &app.tx, &ctx).is_err());
        app.receive(&ctx);
        assert!(app.signal.graph.frame(now, true).children.is_empty());
    }
    #[test]
    fn actions_require_confirmation_and_never_become_shell_text() {
        let ctx = Context::default();
        let mut app = Workbench::new(Options::default(), &ctx);
        app.data.proposal = json!({"state":"eligible","id":"p-test"});
        for action in ["/approve", "/reject"] {
            app.command = action.into();
            app.command(&ctx);
            assert_eq!(app.dialog, Some(Dialog::Decision));
            assert!(app.idle());
            app.dialog = None;
        }
        app.data.status = json!({"active":{"retry-bounds":1}});
        app.command = "/rollback".into();
        app.command(&ctx);
        assert_eq!(app.dialog, Some(Dialog::Rollback));
        app.dialog = None;
        app.command = "/run --allow-live".into();
        app.command(&ctx);
        assert!(app.idle() && app.dialog.is_none() && app.notice.is_some());
        assert!(app.command.is_empty());
    }

    #[test]
    fn offline_stages_update_without_estimated_progress() {
        let mut s = Signal::default();
        s.start(Phase::Build, false);
        assert!(s.flights.is_empty());
        s.start(Phase::Critique, false);
        s.start(Phase::Verify, false);
        assert_eq!(
            s.flights
                .iter()
                .map(|(a, b, _)| (*a, *b))
                .collect::<Vec<_>>(),
            vec![(0, 1), (1, 2)]
        );
        s.flights.clear();
        s.start(Phase::Build, true);
        assert!(s.flights.is_empty());
        assert_eq!(s.active, Some(Phase::Build));
    }

    #[test]
    fn accessible_controls_and_code_in_native_egui_frames() {
        for (w, h) in [(700., 590.), (980., 700.), (1320., 826.)] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            style(&ctx);
            let mut app = Workbench::new(Options::default(), &ctx);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| app.workspace(ui));
            });
            let update = output
                .platform_output
                .accesskit_update
                .expect("Accessibility tree");
            let labels: Vec<_> = update
                .nodes
                .iter()
                .filter_map(|(_, n)| n.label().or_else(|| n.value()))
                .collect();
            for expected in [
                "Projects",
                "Sessions",
                "Knowledge",
                "Skills",
                "Evaluations",
                "Providers",
                "Settings",
                "Run offline",
                "def retry_policy",
            ] {
                assert!(
                    labels.iter().any(|v| v.contains(expected)),
                    "{expected} missing for {w} {labels:?}"
                );
            }
        }
    }
}
