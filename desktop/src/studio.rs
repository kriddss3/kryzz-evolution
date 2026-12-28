//! The default workspace drives an actual Rust app ticket. Only the dedicated
//! offline-demo view uses the retry fixture, synthesised graph or Python bridge.
use crate::{
    bridge::Phase,
    graph::{Failure, State},
    job::{Action, Dispatch, Progress, ResultPage, Review, Session, Worker, STOPPED},
    owner::{self, Res},
    paint::*,
    routing::{ModelInput, Route},
    skill_ui::LibraryView,
    work_plan::{display, Draft},
    Options,
};
use eframe::egui::*;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[path = "codex_ui.rs"]
mod codex_ui;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Page {
    Project,
    Task,
    Verify,
    Builder,
    Work,
    Review,
    Events,
    Skills,
    Settings,
    Agents,
}
const NAV: [(Page, &str, Icon); 9] = [
    (Page::Project, "Project", Icon::Folder),
    (Page::Task, "Task", Icon::Shell),
    (Page::Verify, "Verification", Icon::Checks),
    (Page::Builder, "Providers", Icon::Nodes),
    (Page::Work, "Session", Icon::Layers),
    (Page::Review, "Review", Icon::File),
    (Page::Events, "Activity", Icon::History),
    (Page::Skills, "Skills", Icon::Book),
    (Page::Settings, "Settings", Icon::Gear),
];

struct Pending {
    events: mpsc::Receiver<Progress>,
    done: mpsc::Receiver<Res<ResultPage>>,
    cancel: Arc<AtomicBool>,
    stop_allowed: bool,
}
pub struct Studio {
    draft: Draft,
    page: Page,
    skills: LibraryView,
    diagram: Signal,
    pending: Option<Pending>,
    sheet: Option<Action>,
    replace_session: bool,
    session: Option<Session>,
    review: Option<Review>,
    exported: Option<PathBuf>,
    restored: Option<PathBuf>,
    answer: String,
    import: String,
    picker: codex_ui::Picker,
    target: String,
    patch: String,
    status: String,
    notice: String,
    steps: Vec<String>,
    native: Vec<String>,
    consumed: bool,
    dispatched: bool,
    terminal: String,
    top: bool,
    reduced: bool,
    location: Option<PathBuf>,
}

fn action(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        Button::new(RichText::new(text).monospace().size(14.).color(BLACK))
            .fill(WHITE)
            .min_size(vec2(0., 34.)),
    )
    .clicked()
}
fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(25.).strong().color(WHITE));
}
fn key(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .monospace()
            .size(13.)
            .strong()
            .color(SUB),
    );
}
fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(15.).color(SUB));
}
fn line(ui: &mut Ui, v: &mut String, label: &str, h: &str) {
    let l = ui.label(RichText::new(label).size(14.5));
    ui.add(
        TextEdit::singleline(v)
            .hint_text(h)
            .font(mono(14.))
            .desired_width(f32::INFINITY)
            .margin(vec2(9., 7.)),
    )
    .labelled_by(l.id);
}
fn multi(ui: &mut Ui, text: &mut String, label: &str, rows: usize, code: bool) {
    let id = ui.label(RichText::new(label).size(15.)).id;
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(24. * rows as f32 + 20.)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let font = if code { mono(14.) } else { sans(17.) };
            ui.add(
                TextEdit::multiline(text)
                    .font(font)
                    .desired_width(f32::INFINITY)
                    .desired_rows(rows)
                    .margin(vec2(10., 9.))
                    .char_limit(if code { 1_200_000 } else { 1600 }),
            )
            .labelled_by(id);
        });
}
fn artifact(ui: &mut Ui, label: &str, text: &str) {
    key(ui, label);
    ui.add(
        Label::new(RichText::new(text).font(mono(13.5)))
            .wrap()
            .selectable(true),
    );
}
fn panel(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    Frame::NONE
        .fill(Color32::from_gray(9))
        .stroke((1., Color32::from_gray(83)))
        .inner_margin(13.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        });
}
fn code(ui: &mut Ui, id: &str, text: &str, height: f32, diff: bool) {
    let lines = text.lines().collect::<Vec<_>>();
    let width = (lines.iter().map(|line| line.len()).max().unwrap_or(0) as f32 * 8.65 + 76.)
        .max(ui.available_width() - 12.);
    let h = 21.;
    Frame::NONE
        .stroke((1., Color32::from_gray(68)))
        .inner_margin(4.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.;
            ScrollArea::both()
                .id_salt(id)
                .max_height(height)
                .auto_shrink([false, true])
                .show_rows(ui, h, lines.len(), |ui, range| {
                    ui.set_min_width(width);
                    for i in range {
                        let s = lines[i];
                        let (r, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                        let header = diff
                            && (s.starts_with("+++ ")
                                || s.starts_with("--- ")
                                || s.starts_with("@@"));
                        let (bg, fg) = if header {
                            (Color32::from_gray(27), SUB)
                        } else if diff && s.starts_with('+') {
                            (Color32::from_rgb(5, 34, 12), GREEN)
                        } else if diff && s.starts_with('-') {
                            (
                                Color32::from_rgb(36, 11, 38),
                                Color32::from_rgb(222, 143, 255),
                            )
                        } else {
                            (BLACK, WHITE)
                        };
                        fill(ui, r, bg);
                        right(
                            ui,
                            rect(r.left(), r.top(), 33., h),
                            &(i + 1).to_string(),
                            12.,
                            DIM,
                        );
                        let t = rect(r.left() + 46., r.top(), r.width() - 46., h);
                        if fg == WHITE && s.len() < 800 {
                            syntax(ui, t, s, 14.)
                        } else {
                            left(ui, t, s, 14., fg)
                        }
                    }
                });
        });
}
/// Render the exact frozen strings. Never read a new copy for the confirmation dialog.
fn disclosed(ui: &mut Ui, s: &Session) {
    let editable = s.scope.owner["editable"].as_array();
    let bytes = s.scope.files.values().map(String::len).sum::<usize>();
    key(
        ui,
        &format!(
            "{} SELECTED FILES   /   {bytes} SOURCE BYTES",
            s.scope.files.len()
        ),
    );
    for (name, contents) in &s.scope.files {
        let access = if editable.is_some_and(|e| e.iter().any(|key| key == name)) {
            "EDIT"
        } else {
            "READ"
        };
        CollapsingHeader::new(format!("{access}    {name}    ·    {} B", contents.len()))
            .id_salt((&s.ticket, name))
            .show(ui, |ui| code(ui, name, contents, 200., false));
    }
}
fn key_help(ui: &mut Ui, route: Route) {
    if let Some(name) = route.key_name() {
        let state = if route.key_present() {
            "SET   /   UNVERIFIED"
        } else {
            "MISSING IN THIS SESSION"
        };
        artifact(ui, &format!("KEY VARIABLE   /   {state}"), name);
        hint(ui,"Use a secret manager to launch the verified kryzz-desktop executable with this variable. The CLI launcher clears keys. You can also review a terminal command here. Never paste a key into Kryzz.");
    }
}
fn wire_preview(ui: &mut Ui, s: &Session) {
    CollapsingHeader::new("Inspect public request and exact HTTPS body")
        .id_salt(("https", &s.ticket))
        .show(ui, |ui| {
            artifact(
                ui,
                "PUBLIC REQUEST SHA-256",
                &crate::diff::digest(&s.packet),
            );
            code(ui, "packet", &s.packet, 190., false);
            artifact(ui, "BODY SHA-256", &crate::diff::digest(&s.transport));
            ui.add(
                Label::new(RichText::new(&s.transport).font(mono(12.5)))
                    .wrap()
                    .selectable(true),
            );
        });
    artifact(
        ui,
        "APPROVAL SHA-256",
        s.authorization["approval_sha256"]
            .as_str()
            .unwrap_or_default(),
    );
}
fn summary(r: &Review) -> String {
    let checks = r.report["checks"].as_object().expect("validated check map");
    format!(
        "{} / {} checks passed",
        checks.values().filter(|v| v == &true).count(),
        checks.len()
    )
}

impl Studio {
    pub fn new(o: &Options) -> Self {
        let draft = Draft::new(o);
        let mut skills = LibraryView::for_projects(draft.home.clone());
        if o.skills {
            skills.visit();
        }
        Self {
            draft,
            page: if o.skills {
                Page::Skills
            } else {
                Page::Project
            },
            skills,
            diagram: Signal {
                project: true,
                ..Default::default()
            },
            pending: None,
            sheet: None,
            replace_session: false,
            session: None,
            review: None,
            exported: None,
            restored: None,
            answer: String::new(),
            import: String::new(),
            picker: Default::default(),
            target: String::new(),
            patch: String::new(),
            status: "Choose a project".into(),
            notice: String::new(),
            steps: Vec::new(),
            native: Vec::new(),
            consumed: false,
            dispatched: false,
            terminal: String::new(),
            top: true,
            reduced: o.reduced,
            location: None,
        }
    }
    fn visit(&mut self, page: Page) {
        if self.skills.working() || self.skills.modal_open() {
            return;
        }
        if page == Page::Skills {
            if self.pending.is_some() {
                self.notice =
                    "Wait for the running operation to finish before opening Skills.".into();
                return;
            }
            self.skills.visit();
        }
        self.page = page;
        self.top = true;
    }
    fn reset(&mut self) {
        self.skills.work_session = None;
        self.skills.switch(&self.draft.project);
        self.session = None;
        self.review = None;
        self.exported = None;
        self.restored = None;
        self.answer.clear();
        self.import.clear();
        self.picker = Default::default();
        self.draft.account.forget();
        self.patch.clear();
        self.target.clear();
        self.diagram = Signal {
            project: true,
            ..Default::default()
        };
        self.steps.clear();
        self.native.clear();
        self.location = None;
        self.consumed = false;
        self.dispatched = false;
        self.terminal.clear();
        self.notice.clear();
        self.status = "Edit task".into();
        self.visit(Page::Task)
    }
    fn engine_status(&self) -> &'static str {
        if self.draft.startup.is_err() {
            "CLI unavailable"
        } else if self.draft.route == Route::Codex {
            "Codex interactive"
        } else if !self.draft.direct_available() {
            "Manual handoff only"
        } else if self.draft.route.direct() {
            "Direct API selected"
        } else {
            "Direct API available"
        }
    }
    fn stage(&mut self, i: usize, s: State) {
        self.diagram.stages[i].set(s, Instant::now(), !self.reduced);
    }
    fn start(&mut self, ctx: &Context, a: Action) {
        if self.pending.is_some() || self.skills.working() {
            return;
        }
        let (tt, events) = mpsc::channel();
        let (td, done) = mpsc::channel();
        let cancel = Arc::<AtomicBool>::default();
        let stop_allowed = !matches!(
            &a,
            Action::Export(..)
                | Action::Restore(..)
                | Action::Save(..)
                | Action::Withdraw(..)
                | Action::Handoff(..)
                | Action::ImportCodex(..)
        );
        self.pending = Some(Pending {
            events,
            done,
            cancel: cancel.clone(),
            stop_allowed,
        });
        self.notice.clear();
        self.status = "Starting".into();
        self.visit(Page::Events);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let outcome = Worker {
                cancel,
                emit: &mut |p| {
                    let _ = tt.send(p);
                    ctx.request_repaint();
                },
            }
            .run(a);
            let _ = td.send(outcome);
            ctx.request_repaint();
        });
    }
    fn receive(&mut self, ctx: &Context) {
        self.skills.receive();
        let Some(p) = &self.pending else { return };
        ctx.request_repaint_after(Duration::from_millis(90));
        let result = match p.done.try_recv() {
            Ok(out) => Some(out),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err(
                "The worker exited. Inspect this session before retrying.".into(),
            )),
        };
        let stopped = p.cancel.load(Ordering::Acquire);
        let incoming: Vec<_> = p.events.try_iter().collect();
        for event in incoming {
            match event {
                Progress::Step(i, line) => {
                    if let Some(last) = self.diagram.active {
                        if last as usize != i
                            && self.diagram.stages[last as usize].state == State::Running
                        {
                            self.stage(last as usize, State::Waiting);
                        }
                    }
                    self.diagram.start(
                        [Phase::Build, Phase::Critique, Phase::Verify][i],
                        self.reduced,
                    );
                    self.status = line.clone();
                    self.steps.push(line);
                }
                Progress::Sending => {
                    self.dispatched = true;
                    self.consumed = true;
                }
                Progress::Grading => {
                    self.consumed = true;
                }
                Progress::Location(dir) => self.location = Some(dir),
            }
        }
        if let Some(mut outcome) = result {
            if stopped {
                outcome = Err(if self.dispatched
                    && self
                        .session
                        .as_ref()
                        .is_some_and(|s| s.candidate.is_empty())
                {
                    crate::job::INTERRUPTED
                } else {
                    STOPPED
                }
                .into());
            }
            self.pending = None;
            let stage = self.diagram.active.take().unwrap_or(Phase::Build) as usize;
            self.stage(stage, State::Waiting);
            match outcome {
                Ok(out) => self.accept(out),
                Err(e) => {
                    if !stopped {
                        self.stage(stage, State::Failed(Failure::Operation));
                    }
                    self.status = if stopped {
                        "Stopped"
                    } else {
                        "Operation blocked"
                    }
                    .into();
                    self.notice = e.clone();
                    self.steps.push(e);
                    let next = if self.review.is_some() {
                        Page::Review
                    } else if self.session.is_some() {
                        Page::Work
                    } else {
                        Page::Task
                    };
                    self.visit(next);
                }
            }
        }
    }
    fn accept(&mut self, out: ResultPage) {
        match out {
            ResultPage::CodexStatus(observed) => {
                self.status = format!("Codex   /   {}", observed.state);
                self.draft.account.observed = Some(observed);
                self.visit(Page::Builder);
            }
            ResultPage::Released(s) => {
                self.status = "Packet ready   /   Awaiting reply".into();
                self.session = Some(s);
                self.visit(Page::Work);
            }
            ResultPage::Frozen(s) => {
                self.skills.switch(&s.scope.project);
                self.skills.work_session = Some(s.clone());
                self.session = Some(s);
                self.status = "Snapshot ready".into();
                self.visit(Page::Work);
            }
            ResultPage::Validated(s) => {
                self.session = Some(s);
                self.dispatched = false;
                self.consumed = false;
                self.status = if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.scope.engine.proposal())
                {
                    "Unverified proposal"
                } else {
                    "Reply validated"
                }
                .into();
                self.stage(0, State::Complete);
                self.visit(Page::Work);
            }
            ResultPage::Opened(s) => {
                self.status = "Review CLI scope".into();
                self.visit(Page::Task);
                self.sheet = Some(Action::Freeze(s));
            }
            ResultPage::Withdrawn(ticket) => {
                self.reset();
                self.notice =
                    format!("Withdrew {ticket}. Previously shared files cannot be recalled.");
            }
            ResultPage::Diagnostic(lines) => {
                self.status = "Companion check complete".into();
                self.native = lines;
                self.visit(Page::Builder);
            }
            ResultPage::Reviewed(r) => {
                self.skills.switch(&r.session.scope.project);
                self.skills.work_session = Some(r.session.clone());
                self.status = summary(&r);
                self.stage(0, State::Complete);
                self.stage(
                    1,
                    if r.passed() {
                        State::Complete
                    } else {
                        State::Failed(Failure::Check)
                    },
                );
                self.session = Some(r.session.clone());
                self.suggest(&r, "approved");
                self.review = Some(r);
                self.visit(Page::Review);
            }
            ResultPage::Exported(r, path) => {
                self.status = "Approved and exported".into();
                self.stage(2, State::Complete);
                self.exported = Some(path.clone());
                self.patch = display(&path.with_extension("diff"));
                self.suggest(&r, "original");
                self.visit(Page::Review);
            }
            ResultPage::Restored(_r, path) => {
                self.status = "Original copy restored".into();
                self.stage(2, State::Complete);
                self.restored = Some(path);
                self.visit(Page::Review);
            }
            ResultPage::Saved(path) => {
                self.status = "Approved diff saved".into();
                self.stage(2, State::Complete);
                self.notice = format!("Saved {}", display(&path));
                self.patch.clear();
                self.visit(Page::Review);
            }
        }
        self.steps.push(self.status.clone());
    }
    fn suggest(&mut self, r: &Review, suffix: &str) {
        let root = &r.session.scope.root;
        self.target = display(&root.with_file_name(format!(
            "{}-{}-{suffix}",
            r.session.scope.project,
            r.run()
        )));
    }
    fn controls(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let compact = r.width() < 1190.;
        let side = if compact { 59. } else { 211. };
        let x = r.left();
        let y = r.top();
        logo(ui, rect(x + 10., y + 6., side - 20., 40.), compact);
        divider(ui, x + side, y, r.bottom());
        rule(ui, x, r.right(), y + 53.);
        let blocked = self.skills.modal_open() || self.skills.working();
        let item = |ui: &Ui, loc: f32, name: &str, icon_id: Icon, on: bool, enabled: bool| {
            let tab = rect(x + 8., loc, side - 16., 37.);
            if on {
                fill(ui, tab, Color32::from_gray(32));
                fill(ui, rect(tab.left(), loc, 2., 37.), WHITE);
            }
            let resp = tap(ui, tab, name, name, enabled).on_hover_text(name);
            let c = if on {
                WHITE
            } else if enabled {
                SUB
            } else {
                DIM
            };
            icon(ui.painter(), pos2(x + 29., loc + 18.5), 18., icon_id, c);
            if !compact {
                left(ui, rect(x + 49., loc, side - 56., 37.), name, 14., c)
            }
            resp.clicked()
        };
        let mut loc = y + 66.;
        for (i, (page, label, kind)) in NAV.into_iter().enumerate() {
            if matches!(i, 4 | 7) {
                rule(ui, x + 15., x + side - 15., loc + 5.);
                loc += 15.;
            }
            if item(ui, loc, label, kind, page == self.page, !blocked) {
                self.visit(page)
            }
            loc += 40.;
        }
        if !self.has_rail(r)
            && item(
                ui,
                loc,
                "Agent control",
                Icon::Triad,
                self.page == Page::Agents,
                !blocked,
            )
        {
            self.visit(Page::Agents);
        }
        let demo = item(
            ui,
            r.bottom() - 49.,
            "Offline demo",
            Icon::Play,
            false,
            !blocked && self.pending.is_none(),
        );
        let start = x + side + 17.;
        icon(
            ui.painter(),
            pos2(start + 9., y + 26.),
            18.,
            Icon::Folder,
            WHITE,
        );
        let project = if self.draft.root.as_os_str().is_empty() {
            "Open project"
        } else {
            &self.draft.project
        };
        let pos = rect(start + 25., y + 9., (r.width() * 0.19).min(215.), 34.);
        left(ui, pos, project, 15., WHITE);
        if tap(ui, pos, "project-header", "View project files", !blocked).clicked() {
            self.visit(Page::Project);
        }
        let model = if self.draft.opencode {
            "OpenCode handoff"
        } else {
            self.draft.route.title()
        };
        let right_edge = r.right() - 148.;
        let route = rect(pos.right() + 5., y + 9., 188., 34.);
        divider(ui, pos.right(), y + 15., y + 39.);
        mid(ui, route, model, 14., SUB);
        if tap(
            ui,
            route,
            "route-header",
            "Inspect builder and billing route",
            !blocked,
        )
        .clicked()
        {
            self.visit(Page::Builder)
        }
        if right_edge - route.right() > 158. {
            let budget = if self.draft.route == Route::Codex {
                "External usage"
            } else if self.draft.route.direct() {
                "1 call limit"
            } else {
                "0 model calls"
            };
            right(
                ui,
                rect(route.right(), y + 9., right_edge - route.right() - 16., 34.),
                budget,
                13.,
                SUB,
            );
        }
        let b = rect(right_edge, y + 10., 134., 33.);
        if let Some(p) = &self.pending {
            let stopping = p.cancel.load(Ordering::Acquire);
            let text = if !p.stop_allowed {
                "Writing"
            } else if stopping {
                "Stopping"
            } else {
                "Stop"
            };
            if button(ui, b, "stop-work", text, p.stop_allowed && !stopping, true) {
                p.cancel.store(true, Ordering::Release);
            }
        } else if self.session.is_some() {
            if button(
                ui,
                b,
                "new-session",
                "New session",
                !blocked && self.page != Page::Skills && self.page != Page::Agents,
                false,
            ) {
                self.replace_session = true;
            }
        } else if button(ui, b, "nav-task", "Edit task", !blocked, false) {
            self.visit(Page::Task);
        }
        demo
    }
    fn has_rail(&self, r: Rect) -> bool {
        r.width() >= 1080. && r.height() >= 650. && self.page != Page::Skills
    }

    fn rail(&mut self, ui: &Ui, r: Rect) {
        let x = r.left() + 19.;
        let width = r.width() - 38.;
        let mut y = r.top() + 9.;
        icon(ui.painter(), pos2(x + 9., y + 17.), 19., Icon::Triad, WHITE);
        bold(ui, rect(x + 28., y, width - 28., 35.), "AGENT CONTROL", 16.);
        y += 42.;
        rule(ui, r.left(), r.right(), y);
        let height = ((r.height() - 177.) / 3.).clamp(80., 105.);
        let model = if self.draft.opencode {
            format!("OpenCode / {}", self.draft.model)
        } else {
            self.draft.route.label(&self.draft.model)
        };
        let bill = self.draft.route.billing();
        let verifier = self
            .review
            .as_ref()
            .map(summary)
            .unwrap_or_else(|| "Docker   /   Awaiting checks".into());
        let outcome = if self.restored.is_some() {
            "Originals restored"
        } else if self.exported.is_some() {
            "Approved copy exported"
        } else if self.review.as_ref().is_some_and(|r| r.passed()) {
            "Awaiting your approval"
        } else {
            "Approval required"
        };
        for (i, (name, desc, sub, dest)) in [
            (
                "Builder",
                model.as_str(),
                bill,
                if self.session.is_some() {
                    Page::Work
                } else {
                    Page::Builder
                },
            ),
            (
                "Verifier",
                "Independent checks",
                verifier.as_str(),
                if self.review.is_some() {
                    Page::Review
                } else {
                    Page::Verify
                },
            ),
            ("Export", "Human review", outcome, Page::Review),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(x - 9., y, width + 18., height);
            let state = self.diagram.stages[i].state;
            if tap(ui, area, format!("stage-{i}"), name, true).clicked() {
                self.visit(dest);
            }
            left(
                ui,
                rect(x, y + 10., 32., 20.),
                &format!("0{}", i + 1),
                15.,
                SUB,
            );
            bold(ui, rect(x + 33., y + 8., width - 124., 23.), name, 16.);
            right(
                ui,
                rect(x + width - 121., y + 9., 121., 22.),
                state.label(),
                12.5,
                if state == State::Complete { GREEN } else { SUB },
            );
            left(
                ui,
                rect(x + 33., y + height * 0.41, width - 33., 21.),
                desc,
                14.,
                WHITE,
            );
            left(
                ui,
                rect(x + 33., y + height * 0.41 + 22., width - 33., 18.),
                sub,
                12.8,
                SUB,
            );
            y += height;
            rule(ui, r.left(), r.right(), y);
        }
        let state = if self.pending.is_some() {
            "RUNNING"
        } else if self.exported.is_some() {
            "EXPORTED"
        } else if self.review.is_some() {
            "REVIEW"
        } else if self.session.is_some() {
            "SCOPED"
        } else {
            "IDLE"
        };
        let graph = rect(x, y + 22., width, (r.bottom() - y - 93.).min(width * 0.84));
        if graph.height() > 139. {
            if let Some(i) = self
                .diagram
                .draw(ui, graph, self.reduced, false, "RUST", state)
            {
                self.visit([Page::Work, Page::Verify, Page::Review][i]);
            }
        }
        rule(ui, r.left(), r.right(), r.bottom() - 52.);
        let label = rect(x, r.bottom() - 51., width, 50.);
        left(ui, label, self.engine_status(), 13.5, WHITE);
        right(ui, label, "Settings >", 12., SUB);
        if tap(
            ui,
            label,
            "status-provider",
            "Inspect live coding support",
            true,
        )
        .clicked()
        {
            self.visit(Page::Builder);
        }
    }
    pub fn ui(&mut self, ui: &mut Ui, reduced: &mut bool) -> bool {
        self.reduced = *reduced;
        self.receive(ui.ctx());
        if (self.pending.is_some() || self.skills.working())
            && ui.ctx().input(|i| i.viewport().close_requested())
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            self.notice = "Finish this operation or stop the run before closing.".into();
        }
        let r = ui.max_rect();
        let demo = self.controls(ui, r);
        let x = r.left() + if r.width() < 1190. { 59. } else { 211. };
        let mut body = rect(x + 1., r.top() + 54., r.right() - x - 1., r.height() - 54.);
        if self.page == Page::Skills {
            if self
                .skills
                .ui(ui, body, false, self.pending.is_none())
                .is_some()
            {
                self.visit(if self.session.is_some() {
                    Page::Work
                } else {
                    Page::Project
                });
            }
            return false;
        }
        let wide = self.has_rail(r);
        if wide {
            let w = (r.width() * 0.27).clamp(324., 450.);
            let rail = rect(r.right() - w, body.top(), w, body.height());
            body.max.x = rail.left() - 1.;
            divider(ui, rail.left(), body.top(), body.bottom());
            self.rail(ui, rail);
            if self.page == Page::Agents {
                self.visit(Page::Work);
            }
        }
        if self.page == Page::Agents {
            let ar = Rect::from_center_size(body.center(), vec2(430., body.height()));
            self.rail(ui, ar);
            return false;
        }
        if self.skills.offer && self.skills.startup(ui, &mut body) {
            self.visit(Page::Skills);
        }
        rule(ui, body.left(), body.right(), body.bottom() - 35.);
        let status = rect(
            body.left() + 15.,
            body.bottom() - 34.,
            body.width() - 30.,
            34.,
        );
        let tail = if wide {
            format!(
                "{} files   /   {} editable",
                self.draft.files.len(),
                self.draft.editable.len()
            )
        } else {
            self.engine_status().into()
        };
        left(
            ui,
            rect(status.left(), status.top(), status.width() - 206., 34.),
            &self.status,
            12.5,
            SUB,
        );
        right(ui, status, &tail, 12.5, SUB);
        if tap(ui, status, "status-events", "View activity", true).clicked() {
            self.visit(Page::Events);
        }
        body.max.y -= 36.;
        let mut viewport = ui.new_child(UiBuilder::new().id_salt("workspace-main").max_rect(body));
        viewport.set_clip_rect(body);
        viewport.spacing_mut().item_spacing = vec2(9., 9.);
        viewport
            .style_mut()
            .text_styles
            .insert(TextStyle::Button, mono(14.));
        let mut scroll = ScrollArea::vertical()
            .id_salt(self.page)
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.top) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(&mut viewport, |ui| {
            let padding = if body.width() > 640. { 25. } else { 16. };
            Frame::NONE
                .inner_margin(Margin::symmetric(padding as i8, 19))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if !self.notice.is_empty() {
                        panel(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                key(ui, "NOTICE");
                                if ui.small_button("Dismiss").clicked() {
                                    self.notice.clear()
                                }
                            });
                            ui.label(&self.notice);
                        });
                    }
                    let locked = self.pending.is_some() || self.session.is_some();
                    if locked
                        && matches!(
                            self.page,
                            Page::Project | Page::Task | Page::Verify | Page::Builder
                        )
                    {
                        hint(
                            ui,
                            "This selection is locked. Start a new session to edit it.",
                        );
                    }
                    let result = match self.page {
                        Page::Project => self.project(ui, locked),
                        Page::Task => self.task(ui, locked),
                        Page::Verify => self.verify(ui, locked),
                        Page::Builder => self.builder(ui, locked),
                        Page::Work => self.work(ui),
                        Page::Review => self.review(ui),
                        Page::Events => {
                            self.events(ui);
                            Ok(())
                        }
                        Page::Settings => {
                            self.settings(ui, reduced);
                            Ok(())
                        }
                        Page::Skills | Page::Agents => Ok(()),
                    };
                    if let Err(e) = result {
                        self.notice = e;
                        self.top = true;
                    }
                });
        });
        self.confirm(ui.ctx());
        demo
    }
    fn project(&mut self, ui: &mut Ui, locked: bool) -> Res<()> {
        key(ui, "WORKSPACE   /   01");
        title(
            ui,
            if self.draft.root.as_os_str().is_empty() {
                "Open a project"
            } else {
                "Project files"
            },
        );
        hint(ui,"Choose a trusted browser app. Select individual JavaScript, HTML, CSS and JSON files. At least one ES module is required.");
        let mut next = false;
        let d = &mut self.draft;
        if !locked {
            if let Some(p) = ui.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()))
            {
                d.folder = display(&p);
            }
            line(
                ui,
                &mut d.folder,
                "Source folder",
                "Paste an absolute path or drop a folder here",
            );
            line(
                ui,
                &mut d.manifest,
                "Private owner plan    /    optional",
                "Absolute path to owner.json outside source",
            );
            ui.horizontal_wrapped(|ui| -> Res<()> {
                if action(
                    ui,
                    if d.manifest.is_empty() {
                        "Open folder"
                    } else {
                        "Open folder and plan"
                    },
                ) {
                    d.open(!d.manifest.trim().is_empty())?;
                    self.status = if d.files.is_empty() {
                        "Select files and edit permissions"
                    } else {
                        "Owner plan loaded"
                    }
                    .into();
                    self.notice.clear();
                }
                if !d.manifest.is_empty() && ui.button("Clear plan path").clicked() {
                    d.manifest.clear();
                }
                Ok(())
            })
            .inner?;
            let plan = PathBuf::from(d.manifest.trim());
            if !d.files.is_empty()
                && plan.file_name().is_some_and(|p| p == "owner.json")
                && plan.parent().and_then(Path::parent) == Some(&d.home)
                && action(ui, "Reopen completed review")
            {
                let scope = d.for_review(true)?;
                self.start(
                    ui.ctx(),
                    Action::Reopen(scope, plan.parent().unwrap().to_owned()),
                );
                return Ok(());
            }
        } else {
            artifact(ui, "SOURCE", &display(&d.root));
        }
        if d.root.as_os_str().is_empty() {
            ui.add_space(7.);
            ui.separator();
            title(ui, "How a session works");
            for (n, message) in [
                ("01", "Describe your change and define private checks."),
                (
                    "02",
                    "Choose your builder and review the files it will see.",
                ),
                (
                    "03",
                    "Verify the answer in Docker. Review the diff and export a copy.",
                ),
            ] {
                ui.horizontal_wrapped(|ui| {
                    key(ui, n);
                    ui.label(RichText::new(message).size(15.5));
                });
            }
            ui.separator();
            if d.codex_available() {
                if ui.button("Set up Codex / ChatGPT").clicked() {
                    d.choose_route(Route::Codex)?;
                    self.visit(Page::Builder);
                    return Ok(());
                }
                hint(ui,"Sign in through the official Codex CLI. Review a packet, submit it yourself and import one answer.");
            }
            if d.direct_available() {
                hint(ui,"Manual and direct API proposals available. Provider connection untested. OpenCode automation and paid search are unavailable.");
            }
            hint(ui,"Verification requires Docker in Linux mode and a trusted Node 24 image. To reopen a verdict, select the original folder and saved session’s owner.json.");
            if let Ok(info) = &d.startup {
                if info.legacy || d.home.file_name().is_some_and(|n| n == ".kryzz-native") {
                    hint(ui,"Existing v0.3 projects stay in .kryzz-evolution. This workspace uses separate storage without SQLite migration.");
                }
            }
            if let Err(reason) = &d.startup {
                hint(ui, reason);
                hint(ui,"Rust CLI unavailable. Open Settings to see the required version and launch options.");
            }
            return Ok(());
        }
        ui.separator();
        if !locked {
            key(ui, "SOURCE SCOPE    /    CHECK TO INCLUDE");
            ui.horizontal_wrapped(|ui| -> Res<()> {
                if !d.sub.as_os_str().is_empty() && ui.small_button("Up").clicked() {
                    d.browse(d.sub.parent().unwrap_or(Path::new("")).to_owned())?;
                }
                ui.monospace(format!("./{}", display(&d.sub)));
                Ok(())
            })
            .inner?;
            if d.entries.is_empty() {
                hint(ui,"No eligible files or subfolders here. Check permissions, sizes and file types.");
            }
            ScrollArea::vertical()
                .id_salt("folder-files")
                .max_height(215.)
                .show(ui, |ui| -> Res<()> {
                    for row in d.entries.clone() {
                        let p = d.sub.join(&row.name);
                        if row.dir {
                            if ui.button(format!("{}/", row.name)).clicked() {
                                d.browse(p)?;
                                break;
                            }
                        } else {
                            let path = display(&p).replace('\\', "/");
                            ui.push_id(&path, |ui| {
                                ui.horizontal(|ui| -> Res<()> {
                                    let mut included = d.files.contains_key(&path);
                                    let w = (ui.available_width() - 240.).clamp(98., 270.);
                                    if ui
                                        .add_sized(
                                            [w, 28.],
                                            Checkbox::new(&mut included, &row.name),
                                        )
                                        .changed()
                                    {
                                        d.select(&path)?;
                                    }
                                    if included {
                                        let mut edit = d.editable.contains(&path);
                                        if ui.checkbox(&mut edit, "Allow edits").changed() {
                                            if edit {
                                                d.editable.insert(path.clone());
                                            } else {
                                                d.editable.remove(&path);
                                            }
                                        }
                                        if ui.button("Inspect").clicked() {
                                            d.inspect = path.clone();
                                        }
                                    }
                                    Ok(())
                                })
                                .inner
                            })
                            .inner?;
                        }
                    }
                    Ok(())
                })
                .inner?;
        }
        if !d.files.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if action(ui, "Continue to task") {
                    next = true
                }
                key(
                    ui,
                    &format!(
                        "{} files    /    {} editable",
                        d.files.len(),
                        d.editable.len()
                    ),
                );
            });
            ui.horizontal_wrapped(|ui| {
                for name in d.files.keys() {
                    if ui.selectable_label(&d.inspect == name, name).clicked() {
                        d.inspect = name.clone()
                    }
                }
            });
            if let Some(text) = d.files.get(&d.inspect) {
                code(ui, &d.inspect, text, 330., false)
            }
        }
        if next {
            self.visit(Page::Task)
        }
        Ok(())
    }

    fn task(&mut self, ui: &mut Ui, locked: bool) -> Res<()> {
        key(ui, "WORKSPACE   /   02");
        title(ui, "What should change?");
        if self.draft.root.as_os_str().is_empty() {
            hint(
                ui,
                "Open a project first so this prompt can be tied to real files.",
            );
            if action(ui, "Choose a project") {
                self.visit(Page::Project);
            }
            return Ok(());
        }
        let mut next = None;
        let d = &mut self.draft;
        let check_count = owner::parse(&d.checks)
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or_default();
        if locked {
            artifact(ui, "TASK", &d.goal);
            artifact(ui, "STEPS", &d.steps);
        } else {
            multi(
                ui,
                &mut d.goal,
                if d.objective.is_empty() {
                    "Describe the goal in your own words"
                } else {
                    "Your direction for the builder    /    plain language"
                },
                4,
                false,
            );
            if !d.goal.trim().is_empty() {
                if let Err(problem) =
                    owner::direction(&d.goal.split_whitespace().collect::<Vec<_>>().join(" "))
                {
                    hint(ui, &problem);
                }
            }
            if !d.objective.is_empty() && d.objective != d.goal {
                artifact(ui, "OWNER GOAL   /   INCLUDED UNCHANGED", &d.objective);
            }
            multi(
                ui,
                &mut d.steps,
                "Implementation constraints    /    one per line",
                3,
                false,
            );
            ui.columns(3, |c| {
                line(
                    &mut c[0],
                    &mut d.project,
                    "Native project ID",
                    "lowercase-id",
                );
                line(&mut c[1], &mut d.task_id, "Owner task ID", "new-task-id");
                line(&mut c[2], &mut d.tags, "Tags", "comma, separated");
            });
        }
        ui.separator();
        key(ui, "FILES IN SCOPE");
        ui.horizontal_wrapped(|ui| {
            for name in d.files.keys() {
                let flag = if d.editable.contains(name) {
                    "edit"
                } else {
                    "read"
                };
                if ui.button(format!("{name} / {flag}")).clicked() {
                    d.inspect = name.clone();
                    next = Some(Page::Project);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("Verification   /   {check_count} checks"))
                .clicked()
            {
                next = Some(Page::Verify);
            }
            let route = d.route.title();
            if ui.button(format!("Builder   /   {route}")).clicked() {
                next = Some(Page::Builder);
            }
        });
        if d.route == Route::Codex {
            artifact(ui, "CODEX   /   INTERACTIVE", &d.route.label(&d.model));
            if d.account.client().is_err() && !locked {
                hint(
                    ui,
                    "Choose Builder to confirm ChatGPT sign-in before preparing a snapshot.",
                );
            }
        } else if d.route.direct() {
            artifact(
                ui,
                "DIRECT API   /   1 REQUEST LIMIT",
                &d.route.label(&d.model),
            );
        }
        if !locked {
            hint(ui,"Only the listed files, prompt and public constraints enter the builder request. Owner checks stay local.");
            hint(ui,"Review opens the selection in this native project and saves the local draft. The snapshot requires your separate confirmation.");
            if action(ui, "Review snapshot") {
                let a = Action::Open(d.selection()?);
                self.start(ui.ctx(), a);
                return Ok(());
            }
        } else if ui.button("View session").clicked() {
            next = Some(Page::Work);
        }
        if let Some(p) = next {
            self.visit(p)
        }
        Ok(())
    }
    fn verify(&mut self, ui: &mut Ui, locked: bool) -> Res<()> {
        key(ui, "OWNER PLAN   /   PRIVATE");
        title(ui, "Verification");
        let d = &mut self.draft;
        hint(ui,"The verifier links ES modules and runs your checks in a separate Node 24 container. Use one protected case for behavior to preserve and one target for the change.");
        if locked {
            if self.review.is_some() && action(ui, "View verdict") {
                self.visit(Page::Review);
                return Ok(());
            }
            code(ui, "private-checks", &d.checks, 520., false);
            return Ok(());
        }
        if d.files.is_empty() {
            if action(ui, "Choose source files") {
                self.visit(Page::Project);
            }
            return Ok(());
        }
        let modules: Vec<_> = d
            .files
            .keys()
            .filter(|s| s.ends_with(".mjs") || s.ends_with(".js"))
            .cloned()
            .collect();
        if d.module.is_empty() {
            if let Some(m) = modules.first() {
                d.module = m.clone()
            }
        }
        let mut next = false;
        ui.horizontal_wrapped(|ui| -> Res<()> {
            if action(ui, "Validate owner plan") {
                d.document()?;
                self.status = "Owner plan valid locally".into();
                self.notice.clear();
                next = true;
            }
            if ui.button("Copy plan JSON").clicked() {
                let doc = d.document()?;
                ui.ctx()
                    .copy_text(serde_json::to_string_pretty(&doc).map_err(|_| "Invalid plan.")?);
                self.status = "Private owner plan copied".into();
            }
            Ok(())
        })
        .inner?;
        let n = owner::parse(&d.checks)
            .ok()
            .and_then(|v| v.as_array().map(Vec::len))
            .unwrap_or_default();
        CollapsingHeader::new("Add a pair of function checks")
            .default_open(n == 0)
            .show(ui, |ui| -> Res<()> {
                ui.horizontal_wrapped(|ui| {
                    key(ui, "MODULE");
                    for m in modules {
                        ui.selectable_value(&mut d.module, m.clone(), m);
                    }
                });
                line(
                    ui,
                    &mut d.function,
                    "Exported JavaScript function",
                    "functionName",
                );
                for (i, name) in ["Protected behavior", "Target behavior"].iter().enumerate() {
                    ui.columns(2, |c| {
                        line(
                            &mut c[0],
                            &mut d.inputs[2 * i],
                            &format!("{name}   /   arguments"),
                            "[2, 5]",
                        );
                        line(
                            &mut c[1],
                            &mut d.inputs[2 * i + 1],
                            "Expected JSON result",
                            "2",
                        );
                    });
                }
                if ui.button("Add both checks").clicked() {
                    d.pair()?;
                    self.notice.clear();
                }
                Ok(())
            })
            .body_returned
            .transpose()?;
        multi(
            ui,
            &mut d.checks,
            &format!("Owner checks    /    {n} defined    /    editable JSON"),
            10,
            true,
        );
        hint(ui,"For custom call, contains and absent checks, use the owner JSON format. The builder cannot change these expectations.");
        if next {
            self.visit(Page::Task);
        }
        Ok(())
    }
    fn builder(&mut self, ui: &mut Ui, locked: bool) -> Res<()> {
        key(ui, "BUILD ROUTE   /   01");
        title(ui, "Providers");
        let d = &mut self.draft;
        let mut diagnostic = None;
        let available = d.direct_available();
        let mut chosen = d.route;
        ui.add_enabled_ui(!locked, |ui| {
            if available {
                key(ui, "DIRECT API   /   ONE REQUEST");
                ui.horizontal_wrapped(|ui| {
                    for route in Route::ALL.into_iter().filter(|r| r.direct()) {
                        ui.selectable_value(&mut chosen, route, route.title());
                    }
                });
            }
            key(ui, "INTERACTIVE   /   COPY AND IMPORT");
            ui.horizontal_wrapped(|ui| {
                for route in Route::ALL
                    .into_iter()
                    .filter(|r| !r.direct() && (*r != Route::Codex || d.codex_available()))
                {
                    ui.selectable_value(&mut chosen, route, route.title());
                }
            });
            d.choose_route(chosen)?;
            if chosen == Route::Manual {
                ui.checkbox(&mut d.opencode, "OpenCode handoff   /   user operated");
            }
            ui.add_space(3.);
            let label = ui.label(
                RichText::new(if chosen == Route::Codex {
                    "Exact model available in your Codex account"
                } else if chosen.direct() {
                    "Exact provider model ID"
                } else {
                    "External model or operator ID"
                })
                .size(14.5),
            );
            let mut model = ModelInput {
                text: &mut d.model,
                refused: false,
            };
            ui.add(
                TextEdit::singleline(&mut model)
                    .id_salt(("selected-model", chosen))
                    .hint_text(if chosen == Route::Codex {
                        "Example    gpt-5.4"
                    } else if chosen == Route::OpenRouter {
                        "vendor/model"
                    } else {
                        "Model ID only"
                    })
                    .font(mono(14.))
                    .desired_width(f32::INFINITY)
                    .margin(vec2(9., 7.)),
            )
            .labelled_by(label.id);
            if model.refused {
                self.notice =
                    "Enter a public model ID only. The rejected text was discarded.".into();
            }
            if !d.model.is_empty() {
                if let Err(e) = chosen.validate(&d.model) {
                    hint(ui, &e);
                }
            }
            Ok::<(), String>(())
        })
        .inner?;
        if d.route == Route::Codex {
            if let Some(a) = codex_ui::account(ui, d, locked)? {
                self.start(ui.ctx(), a);
                return Ok(());
            }
        } else {
            panel(ui, |ui| {
                key(ui, d.route.billing());
                if d.route.direct() {
                    if let Ok(dest) = d.route.destination() {
                        artifact(ui, "HTTPS ENDPOINT", dest);
                    }
                    hint(ui,"Provider connection untested. One request, 60 seconds, 50,000 total tokens, 4,096 output. API billing is separate from subscriptions.");
                    hint(ui,"Review the snapshot and confirm one paid request. Your provider sets the price. No automatic retries or fallback.");
                    key_help(ui, d.route);
                } else if d.opencode {
                    hint(ui,"OpenCode is a manual transfer. Start your own trusted client with tools disabled. Its account terms and usage limits apply.");
                } else if d.route == Route::Alibaba {
                    hint(ui,"Transfer the request through a client permitted by your Alibaba Token Plan. Its terms apply.");
                } else {
                    hint(ui,"Copy the request to an operator and import their reply. An external client may charge you.");
                }
                if !available {
                    hint(ui,"Direct coding is unavailable with this CLI. No automatic provider was selected.");
                }
            });
        }
        key(ui, "INDEPENDENT VERIFIER   /   NO MODEL");
        ui.add_enabled_ui(!locked, |ui| {
            line(
                ui,
                &mut d.grader,
                "Local Node 24 Docker image",
                "Image tag or ID",
            )
        });
        hint(
            ui,
            if self.review.is_some() {
                "The independent Docker verifier completed this run."
            } else {
                "Docker readiness is checked when you run verification. Use a trusted local Linux image with prlimit. No image pull."
            },
        );
        if action(
            ui,
            if locked {
                "Back to session"
            } else {
                "Back to task"
            },
        ) {
            self.visit(if locked { Page::Work } else { Page::Task });
            return Ok(());
        }
        if d.startup.as_ref().is_ok_and(|v| v.companion) {
            ui.separator();
            key(ui, "OPTIONAL LINUX COMPANION   /   0.4.0");
            if let Some(s) = self.session.as_ref().filter(|_| self.pending.is_none()) {
                hint(ui,"Inspect local OpenCode isolation by image ID. Leave the field empty for the offline protocol fixture. Neither sends project files or enables live work.");
                line(ui, &mut d.helper.image, "Builder image ID", "sha256:…");
                if ui
                    .button(if d.helper.image.is_empty() {
                        "Check offline replay"
                    } else {
                        "Probe local builder"
                    })
                    .clicked()
                {
                    diagnostic = Some(Action::Inspect(s.clone(), d.helper.clone()));
                }
                for line in &self.native {
                    hint(ui, line);
                }
            } else {
                hint(ui,"After creating a snapshot you can inspect the engine catalog, run a zero-call protocol replay or probe a local image.");
            }
        }
        if let Some(a) = diagnostic {
            self.start(ui.ctx(), a);
        }
        Ok(())
    }
    fn work(&mut self, ui: &mut Ui) -> Res<()> {
        key(ui, "SESSION   /   FROZEN SNAPSHOT");
        let Some(s) = &self.session else {
            title(ui, "No active snapshot");
            if self.pending.is_some() {
                if action(ui, "View activity") {
                    self.visit(Page::Events)
                }
            } else if action(ui, "Prepare a task") {
                self.visit(Page::Task);
            }
            return Ok(());
        };
        title(
            ui,
            if self.draft.opencode {
                "OpenCode handoff"
            } else {
                self.draft.route.title()
            },
        );
        ui.horizontal_wrapped(|ui| {
            key(ui, &s.ticket);
            key(
                ui,
                &format!(
                    "{} files  /  {} editable",
                    s.scope.files.len(),
                    self.draft.editable.len()
                ),
            );
        });
        if self.pending.is_some() {
            if action(ui, "View running operation") {
                self.visit(Page::Events)
            }
            return Ok(());
        }
        if self.review.is_none() && !self.consumed && ui.button("Withdraw ticket").clicked() {
            self.sheet = Some(Action::Withdraw(s.clone()));
        }
        if self.review.is_some() {
            if action(ui, "Inspect diff and verdict") {
                self.visit(Page::Review);
                return Ok(());
            }
        } else if self.consumed {
            hint(
                ui,
                "This run ended. Review Activity and create a new ticket before retrying.",
            );
            if action(ui, "Start another session") {
                self.reset();
            }
            return Ok(());
        } else if s.candidate.is_empty() && s.scope.engine.codex() {
            if let Some(action) = codex_ui::session(
                ui,
                s,
                &mut self.picker,
                &mut self.answer,
                &mut self.import,
                &mut self.status,
            )? {
                self.sheet = Some(action);
            }
            return Ok(());
        } else if s.candidate.is_empty() && self.draft.route.direct() {
            let can_launch = self.draft.route.key_present();
            panel(ui, |ui| {
                key(ui, "ONE API REQUEST   /   AWAITING APPROVAL");
                artifact(ui, "PROVIDER AND MODEL", &s.scope.engine.label());
                artifact(
                    ui,
                    "HTTPS ENDPOINT",
                    s.authorization["endpoint"].as_str().unwrap_or_default(),
                );
                hint(
                    ui,
                    "60 seconds   /   50,000 total tokens   /   4,096 output tokens",
                );
                if !can_launch {
                    hint(ui,"No key in this process. Review the command, run it in your authorized terminal, then load the returned proposal here.");
                }
            });
            ui.horizontal_wrapped(|ui| -> Res<()> {
                if action(
                    ui,
                    if can_launch {
                        "Review API charge"
                    } else {
                        "Review terminal command"
                    },
                ) {
                    self.sheet = Some(Action::Send(Box::new(Dispatch::review(s)?)));
                }
                if !can_launch && ui.button("Load terminal proposal").clicked() {
                    self.sheet = Some(Action::ImportProposal(s.clone()));
                }
                Ok(())
            })
            .inner?;
            if !self.terminal.is_empty() {
                if self.terminal.starts_with('[') {
                    hint(ui, "This path needs individual arguments. The JSON below is data. Do not paste it into a shell. Review each argument or launch the verified app through your secret manager.");
                    artifact(ui, "ARGUMENT LIST   /   JSON", &self.terminal);
                } else {
                    artifact(
                        ui,
                        if cfg!(windows) {
                            "POWERSHELL   /   REVIEW BEFORE EXECUTION"
                        } else {
                            "TERMINAL   /   REVIEW BEFORE EXECUTION"
                        },
                        &self.terminal,
                    );
                    if ui.button("Copy reviewed command").clicked() {
                        ui.ctx().copy_text(self.terminal.clone());
                        self.status = "Command copied".into();
                    }
                }
            }
            artifact(ui, "TASK", &s.scope.prompt);
            disclosed(ui, s);
            wire_preview(ui, s);
            key_help(ui, self.draft.route);
            return Ok(());
        } else if s.candidate.is_empty() {
            if s.scope.engine.opencode {
                panel(ui, |ui| {
                    key(ui, "OPENCODE   /   MANUAL TRANSFER");
                    hint(ui,"Start OpenCode in an empty trusted folder. Select your account yourself and disable tools. Share only the request below and paste the JSON reply here. Account limits and charges may apply.");
                });
            }
            hint(ui,"Share only the request with your chosen operator. It includes your selected source text. The private checks and project folder stay here.");
            ui.horizontal_wrapped(|ui| {
                if action(ui, "Copy request") {
                    ui.ctx().copy_text(s.packet.clone());
                    self.status = "Request copied to clipboard".into();
                }
                if ui.button("Copy request path").clicked() {
                    ui.ctx()
                        .copy_text(display(&s.dir.join("handoff/request.json")));
                    self.status = "Request file path copied".into();
                }
            });
            CollapsingHeader::new("Inspect outgoing JSON").show(ui, |ui| {
                code(ui, "request", &s.packet, 260., false);
            });
            ui.separator();
            line(
                ui,
                &mut self.import,
                "Load response file    /    optional",
                "Absolute path to the reply JSON",
            );
            if !self.import.trim().is_empty() && ui.button("Read response").clicked() {
                self.answer = owner::read_text(Path::new(self.import.trim()), 1_200_000)?;
                self.status = "Reply loaded for review".into();
                self.notice.clear();
            }
            multi(
                ui,
                &mut self.answer,
                "Paste or inspect the JSON answer",
                5,
                true,
            );
            hint(ui,"Return the exact ticket and a changes array. Each item needs path and full content with a final newline.");
            if action(ui, "Validate reply") {
                owner::reply(&self.answer)?;
                self.start(ui.ctx(), Action::Validate(s.clone(), self.answer.clone()));
                return Ok(());
            }
        } else {
            if s.scope.engine.codex() {
                key(ui, "IMPORTED DIFF   /   UNVERIFIED");
                hint(
                    ui,
                    &format!(
                        "{}   /   Supplied by you. External usage and cost unknown.",
                        s.scope.engine.label()
                    ),
                );
                artifact(
                    ui,
                    "RETURNED FILE SHA-256",
                    s.proposal["file_sha256"].as_str().unwrap_or_default(),
                );
                if !s.proposal["reported_usage"].is_null() {
                    artifact(
                        ui,
                        "REPORTED USAGE   /   UNVERIFIED",
                        &s.proposal["reported_usage"].to_string(),
                    );
                }
                code(ui, "codex-diff", &s.proposed_diff, 205., true);
                hint(
                    ui,
                    "Import validates the ticket and scope. Run independent checks before export.",
                );
            } else if s.scope.engine.direct() {
                key(ui, "PROPOSED DIFF   /   UNVERIFIED");
                hint(
                    ui,
                    &format!(
                        "{}   /   1 call   /   {} tokens   /   cost unknown",
                        s.scope.engine.label(),
                        s.proposal["tokens"]
                    ),
                );
                code(ui, "proposed", &s.proposed_diff, 205., true);
                hint(ui,"The CLI accepted this proposal. Only an independent passing verdict can unlock export.");
            } else {
                panel(ui, |ui| {
                    key(ui, "REPLY VALIDATED   /   UNGRADED");
                    artifact(ui, "CANDIDATE SHA-256", &s.candidate);
                    hint(
                        ui,
                        "The ticket and file scope are valid. No answer code has run.",
                    );
                });
            }
            line(
                ui,
                &mut self.draft.grader,
                "Trusted local Node 24 Docker image",
                "Image tag or ID",
            );
            hint(ui,"Run the candidate inside the isolated verifier. This consumes the ticket. A failed verdict blocks export.");
            if action(ui, "Run independent checks") {
                self.sheet = Some(Action::Check(s.clone(), self.draft.grader.clone()));
            }
            let mut reopen = false;
            CollapsingHeader::new("Verify with the Rust CLI").show(ui,|ui|{
                hint(ui,"If this window cannot reach Docker, review and run these two argument lists with the same trusted Rust CLI and local paths. This executes the candidate in the verifier. Then reload its verdict.");
                let args=s.verifier_steps(&self.draft.grader);
                artifact(ui,"ARGUMENTS   /   JSON",&args.to_string());
                if ui.button("Copy argument lists").clicked(){ui.ctx().copy_text(args.to_string());}
                reopen=ui.button("Reload CLI verdict").clicked();
            });
            if reopen {
                self.start(ui.ctx(), Action::Reopen(s.scope.clone(), s.dir.clone()));
                return Ok(());
            }
            CollapsingHeader::new("Inspect answer").show(ui, |ui| {
                code(ui, "validated", &s.answer, 280., false);
            });
        }
        ui.separator();
        artifact(ui, "REQUESTED CHANGE", &s.scope.prompt);
        if let Some(goal) = s.scope.owner["goal"]
            .as_str()
            .filter(|goal| *goal != s.scope.prompt)
        {
            artifact(ui, "OWNER GOAL", goal);
        }
        artifact(ui, "PRIVATE SESSION", &display(&s.dir));
        Ok(())
    }

    fn review(&mut self, ui: &mut Ui) -> Res<()> {
        let Some(r) = &self.review else {
            title(ui, "Review");
            hint(ui,"The independent verifier returns a check-by-check verdict and a unified diff. Only passing changes can be approved.");
            if action(
                ui,
                if self.session.is_none() {
                    "Prepare a task"
                } else {
                    "View session"
                },
            ) {
                self.visit(if self.session.is_none() {
                    Page::Task
                } else {
                    Page::Work
                });
            }
            return Ok(());
        };
        key(ui, &format!("INDEPENDENT VERDICT   /   {}", r.run()));
        title(ui, &summary(r));
        ui.horizontal_wrapped(|ui| {
            for (name, pass) in r.report["checks"].as_object().unwrap() {
                let label = if pass == true {
                    format!("+ {name}")
                } else {
                    format!("FAIL {name}")
                };
                ui.label(
                    RichText::new(label)
                        .font(mono(13.5))
                        .color(if pass == true { GREEN } else { WHITE }),
                );
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            key(ui, "CANDIDATE DIFF");
            if ui.small_button("Copy diff").clicked() {
                ui.ctx().copy_text(r.diff.clone());
                self.status = "Diff copied".into();
            }
        });
        code(
            ui,
            "candidate",
            &r.diff,
            (ui.ctx().screen_rect().height() * 0.37).clamp(200., 440.),
            true,
        );
        CollapsingHeader::new("Inspect checked hashes and verifier report").show(ui, |ui| {
            artifact(ui, "REVIEW SHA-256", &r.pin());
            artifact(
                ui,
                "CLI REPORT",
                &serde_json::to_string_pretty(&r.report).unwrap_or_default(),
            );
        });
        if self.pending.is_some() {
            hint(ui, "Writing the requested artifact.");
            return Ok(());
        }
        if let Some(path) = &self.exported {
            artifact(ui, "APPROVED COPY", &display(path));
            if let Some(p) = &self.restored {
                artifact(ui, "ORIGINAL COPY", &display(p));
            } else {
                if !self.patch.is_empty() {
                    line(
                        ui,
                        &mut self.patch,
                        "Save approved patch to a new file",
                        "New .diff path",
                    );
                    if ui.button("Save approved diff").clicked() {
                        self.start(
                            ui.ctx(),
                            Action::Save(r.clone(), PathBuf::from(self.patch.trim())),
                        );
                        return Ok(());
                    }
                }
                line(
                    ui,
                    &mut self.target,
                    "Restore the original snapshot to a new folder",
                    "Unused absolute path",
                );
                if ui.button("Review rollback").clicked() {
                    self.sheet = Some(Action::Restore(
                        r.clone(),
                        PathBuf::from(self.target.trim()),
                    ));
                }
            }
        } else if r.passed() {
            line(
                ui,
                &mut self.target,
                "Export to a new folder    /    original source stays untouched",
                "Unused absolute path",
            );
            if action(ui, "Review and approve") {
                self.sheet = Some(Action::Export(
                    r.clone(),
                    PathBuf::from(self.target.trim()),
                    r.pin(),
                ));
            }
        } else {
            hint(ui,"Verification failed. Export is blocked. Review the failing checks before requesting a new answer.");
            if action(ui, "Start another session") {
                self.reset();
            }
        }
        Ok(())
    }
    fn events(&mut self, ui: &mut Ui) {
        key(ui, "SESSION   /   ACTIVITY");
        title(ui, &self.status);
        if let Some(dir) = self.location.clone() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy session path").clicked() {
                    ui.ctx().copy_text(display(&dir));
                }
                if self.review.is_some() && action(ui, "View verdict") {
                    self.visit(Page::Review);
                }
            });
        }
        if self.steps.is_empty() {
            hint(
                ui,
                "This session has no operations yet. Review a task snapshot to begin.",
            );
        }
        for (title, items) in [
            ("DESKTOP", &self.steps),
            ("OFFLINE COMPANION", &self.native),
        ] {
            if items.is_empty() {
                continue;
            }
            ui.separator();
            key(ui, title);
            for (i, t) in items.iter().enumerate() {
                ui.label(RichText::new(format!("{:02}   {t}", i + 1)).font(mono(14.)));
            }
        }
    }
    fn settings(&mut self, ui: &mut Ui, reduced: &mut bool) {
        title(ui, "Settings");
        ui.checkbox(reduced, "Reduce motion and disable flashes");
        ui.separator();
        key(ui, "RUST PROJECT RUNTIME");
        match &self.draft.startup {
            Ok(v) if v.codex && v.direct => hint(ui,"Interactive Codex and direct API routes are available. Accounts, usage and live access are unverified. OpenCode automation and paid search are unavailable."),
            Ok(v) if v.direct => hint(ui,"Manual and direct API proposals available. Provider connection untested. OpenCode automation and paid search are unavailable."),
            Ok(_) => hint(ui, "Manual projects available. Direct API and OpenCode live runs unavailable."),
            Err(e) => hint(ui, e),
        }
        hint(
            ui,
            &format!(
                "Project workflow requires Kryzz {}. The offline demo is separate.",
                crate::job::RUST_RELEASE
            ),
        );
        match &self.draft.cli {
            Ok(b) => {
                artifact(ui, "CLI", &display(&b.path));
                artifact(ui, "EXPECTED SHA-256", &b.sha256);
                if ui.button("Verify local executable hash").clicked() {
                    self.notice = match b.checked() {
                        Ok(_) => {
                            "CLI hash matches. The CLI version is checked before planning.".into()
                        }
                        Err(e) => e,
                    };
                    self.top = true;
                }
            }
            Err(e) => {
                hint(ui, e);
            }
        }
        hint(ui,"Launch with --rust-cli PATH and --rust-sha256 DIGEST from a verified release. Use --engine and --engine-sha256 for the optional helper.");
        artifact(ui, "NATIVE STORAGE", &display(&self.draft.home));
        hint(ui,"Each snapshot has its own local session folder. Legacy SQLite projects stay in .kryzz-evolution. This build does not migrate them. Session files remain on disk after closing.");
        ui.separator();
        key(ui, self.engine_status());
        if ui.button("View providers and verifier").clicked() {
            self.visit(Page::Builder);
        }
    }
    fn confirm(&mut self, ctx: &Context) {
        if self.replace_session {
            let result=Modal::new(Id::new("new-snapshot")).show(ctx,|ui|{
                ui.set_width((ctx.screen_rect().width()-60.).min(450.));
                title(ui,"Start another session?");
                hint(ui,"The task and file selection will be kept. The current ticket, answer and review will close. Their saved files stay in the private session directory.");
                if let Some(dir)=&self.location{artifact(ui,"CURRENT SESSION",&display(dir));}
                if self.session.is_some()&&!self.consumed{hint(ui,"This leaves the ticket pending. Use Withdraw ticket in Session to invalidate it first.");}
                ui.horizontal_wrapped(|ui|{
                    if action(ui,"New session"){self.replace_session=false;self.reset();}
                    if ui.button("Keep current").clicked(){self.replace_session=false;}
                });
            });
            if result.should_close() {
                self.replace_session = false
            }
            return;
        }
        let Some(a) = &mut self.sheet else { return };
        let mut yes = false;
        let mut no = false;
        let result=Modal::new(Id::new("review-approval")).show(ctx,|ui|{
            ui.set_width((ctx.screen_rect().width()-64.).min(576.));
            let label=match a{
                Action::Handoff(..)=>"Authorize local handoff",
                Action::ImportCodex(..)=>"Import reviewed answer",
                Action::Send(_) if self.draft.route.key_present()=>"Approve and send once",
                Action::Send(_)=>"Show approved command",
                Action::ImportProposal(_)=>"Load proposal",
                Action::Freeze(_)=>"Create snapshot",Action::Check(..)=>"Run verifier",
                Action::Withdraw(..)=>"Withdraw ticket",Action::Export(..)=>"Approve and export",
                Action::Restore(..)=>"Confirm rollback",_=>return
            };
            title(ui,label);
            // Keep the provider confirmation, three independent permissions and the action row in
            // view even at the supported 700 x 590 minimum viewport.
            let reserved = if matches!(a,Action::Handoff(..)){350.}else{215.};
            ScrollArea::vertical().max_height((ctx.screen_rect().height()-reserved).max(140.)).show(ui,|ui|{
                match a{
                    Action::Handoff(s,_)=>codex_ui::approve(ui,s),
                    Action::ImportCodex(s,r)=>codex_ui::inspect(ui,s,r),
                    Action::Send(dispatch)=>{
                        let s=&dispatch.session;
                        key(ui,"DIRECT API   /   BILLABLE");
                        artifact(ui,"PROVIDER AND MODEL",&s.scope.engine.label());
                        if let Ok(dest)=s.scope.engine.destination(){artifact(ui,"HTTPS ENDPOINT",dest);}
                        hint(ui,"One request, 60 seconds, 50,000 total tokens and 4,096 output tokens. No retries, revision or fallback. Stopping cannot recall files or undo a charge. Set a spending limit with your provider.");
                        if s.scope.engine.provider=="openrouter" {hint(ui,"OpenRouter may select an upstream provider for this model.");}
                        artifact(ui,"CREDENTIAL VARIABLE",s.authorization["credential_env"].as_str().unwrap_or_default());
                        artifact(ui,"PROMPT",&s.scope.prompt);
                        disclosed(ui,s);
                        wire_preview(ui,s);
                    }
                    Action::ImportProposal(s)=>{
                        hint(ui,"Load only the proposal from the reviewed job. No request will be sent.");
                        artifact(ui,"PROPOSAL DIRECTORY",&display(&s.dir.join("proposal")));
                    }
                    Action::Freeze(s)=>{
                        let scope=&s.scope;
                        hint(ui,"Freeze the listed files and save one request locally. The builder gets no files until you share or approve them.");
                        artifact(ui,"CLI SCOPE SHA-256",s.opened["scope_sha256"].as_str().unwrap_or_default());
                        artifact(ui,"PROMPT",&scope.prompt);
                        hint(ui,"No API call now   /   120 s grading   /   192 KiB replacements");
                        artifact(ui,"PROJECT",&display(&scope.root));
                        artifact(ui,"GOAL",scope.owner["goal"].as_str().unwrap_or_default());
                        disclosed(ui,s);
                        artifact(ui,"BUILDER",&scope.engine.label());
                        artifact(ui,"SOURCE SHA-256",&scope.source_hash());
                        artifact(ui,&format!("OWNER SHA-256   /   {} PRIVATE CHECKS",scope.owner["checks"].as_array().unwrap().len()),&scope.owner_hash());
                    }
                    Action::Check(s,grader)=>{
                        hint(ui,"This runs candidate code inside the trusted local Linux Docker verifier and consumes the ticket. No model call or export.");
                        artifact(ui,"LOCAL IMAGE",grader);artifact(ui,"CANDIDATE SHA-256",&s.candidate);
                    }
                    Action::Withdraw(s)=>{
                        if s.scope.engine.codex(){hint(ui,"Stop any external session in Codex yourself. This only cancels local import and approval.");}
                        artifact(ui,"TICKET",&s.ticket);hint(ui,"Invalidate this request. Copies already shared and provider charges cannot be recalled.");
                    }
                    Action::Export(r,p,pin)=>{
                        hint(ui,"Approve only after inspecting the whole diff. Export the verified files into a new folder. Source stays untouched.");
                        artifact(ui,"PATCH SHA-256",r.report["diff"].as_str().unwrap_or_default());artifact(ui,"RUN",r.run());artifact(ui,"EXPORT TO",&display(p));artifact(ui,"REVIEW SHA-256",pin);
                    }
                    Action::Restore(r,p)=>{
                        hint(ui,"Record a rollback and restore the original selected files into a separate, new folder. Existing copies stay intact.");
                        artifact(ui,"RUN",r.run());artifact(ui,"RESTORE TO",&display(p));
                    }
                    _=>{}
                }
            });
            ui.separator();
            let allowed=if let Action::Handoff(_,grants)=a{codex_ui::grants(ui,grants)}else if let Action::Send(dispatch)=a {
                let label="I approve sharing these files and paying for one request.";
                ui.checkbox(&mut dispatch.understood,label);
                dispatch.understood
            }else{true};
            ui.horizontal_wrapped(|ui|{
                if allowed {yes=action(ui,label);}
                no=ui.button("Cancel").clicked();
            });
        });
        if yes {
            let mut a = self.sheet.take().unwrap();
            if let Action::Send(dispatch) = &mut a {
                if let Err(e) = dispatch.confirm() {
                    self.notice = e;
                    return;
                }
                if !self.draft.route.key_present() {
                    self.terminal = dispatch.session.terminal_preview().unwrap_or_else(|e| {
                        self.notice = e;
                        String::new()
                    });
                    self.status = "Command reviewed   /   Nothing sent".into();
                    self.top = true;
                    return;
                }
            }
            self.start(ctx, a);
        } else if no || result.should_close() {
            self.sheet = None;
        }
    }
}

#[cfg(test)]
#[path = "studio_tests.rs"]
mod tests;
