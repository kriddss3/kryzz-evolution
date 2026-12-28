//! Native view over the same Rust library used by kryzz-skills. There is no
//! command parsing, executable discovery or HTTP access in the UI layer.
use crate::{app::Page, bridge::Cli, paint::*};
use eframe::egui::*;
use kryzz_skills::{Action, Change, Draft, Library, Record, Skill, Snapshot};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const TABS: [(&str, &str); 3] = [
    ("builtin", "Built-in"),
    ("installed", "Installed by you"),
    ("learned", "Learned by Kryzz"),
];

enum Popup {
    Import,
    New,
    Settings,
    Review(Vec<Record>, String),
    Confirm(Box<Record>, Change),
    Provenance(Box<Skill>),
}
pub struct LibraryView {
    pub offer: bool,
    source: Library,
    native: Option<Cli>,
    pub project_mode: bool,
    pub work_session: Option<crate::job::Session>,
    snapshot: Option<Arc<Snapshot>>,
    loading: bool,
    receiver: Option<mpsc::Receiver<kryzz_skills::Result<Snapshot>>>,
    tab: usize,
    query: String,
    key: String,
    status: String,
    popup: Option<Popup>,
    path: String,
    draft: Draft,
    checking: bool,
    select_pending: bool,
}
fn make_draft() -> Draft {
    Draft {
        id: String::new(),
        title: String::new(),
        summary: String::new(),
        body: String::new(),
        version: "1.0.0".into(),
        license: "Unspecified".into(),
    }
}
fn caption(ui: &mut Ui, s: impl Into<String>) {
    ui.label(RichText::new(s).monospace().size(12.5).color(SUB));
}
fn field(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(90., 17.), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(90.);
            caption(ui, key);
        });
        ui.add(
            Label::new(RichText::new(value).monospace().size(13.5))
                .wrap()
                .selectable(true),
        );
    });
}
fn scroll_child(ui: &mut Ui, r: Rect, id: impl std::hash::Hash, content: impl FnOnce(&mut Ui)) {
    let mut pane = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    pane.set_clip_rect(r);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut pane, |ui| {
            ui.set_max_width((r.width() - 12.).max(1.));
            ui.spacing_mut().item_spacing.y = 8.;
            content(ui)
        });
}

impl LibraryView {
    pub fn new(cli: &Cli) -> Self {
        // Share CLI reference storage. Keep the existing desktop project
        // ledger separate. A development override isolates both for tests.
        let mut source = Library {
            project: cli.project.clone(),
            project_home: cli.home.clone(),
            ..Library::default()
        };
        if cli.is_native() {
            // skills-core v1 requires an absolute path for its legacy reader.
            // An empty path disables that reader before any filesystem access.
            // Native lessons are fetched exclusively through the paired CLI.
            source.project_home = PathBuf::new();
        }
        if let Some(home) = std::env::var_os("KRYZZ_DESKTOP_HOME") {
            source.home = PathBuf::from(home)
        } else if let Some(root) = std::env::var_os("KRYZZ_HOME") {
            source.home = PathBuf::from(root);
        }
        Self {
            native: cli.is_native().then(|| cli.clone()),
            project_mode: false,
            work_session: None,
            offer: true,
            source,
            snapshot: None,
            loading: true,
            receiver: None,
            tab: 0,
            query: String::new(),
            key: String::new(),
            status: String::new(),
            popup: None,
            path: String::new(),
            draft: make_draft(),
            checking: false,
            select_pending: false,
        }
    }
    pub fn for_projects(home: PathBuf) -> Self {
        let mut view = Self::new(&Cli::new(None, "workbench".into()));
        view.source.project_home = PathBuf::new();
        view.project_mode = true;
        view.source.home = home;
        view
    }
    pub fn visit(&mut self) {
        self.loading = true;
        self.offer = false;
        self.popup = None;
    }
    pub fn working(&self) -> bool {
        self.receiver.is_some()
    }
    pub fn switch(&mut self, name: &str) {
        if let Some(cli) = &mut self.native {
            cli.project = name.into();
        }
        self.source.project = name.into();
        self.snapshot = None;
        self.receiver = None;
        self.key.clear();
        self.popup = None;
        self.status.clear();
        self.checking = false;
    }
    pub fn modal_open(&self) -> bool {
        self.popup.is_some()
    }
    pub fn receive(&mut self) {
        let Some(rx) = &self.receiver else { return };
        let outcome = match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err("Registry worker unavailable. Refresh to retry.".into()),
            Ok(result) => result,
        };
        self.receiver = None;
        self.checking = false;
        match outcome {
            Ok(doc) => {
                if self.select_pending {
                    self.tab = 1;
                    self.query.clear();
                    self.draft = make_draft();
                    self.path.clear();
                    if let Some(row) = doc.items.iter().find(|r| {
                        r.scope == "installed"
                            && r.pending.is_some()
                            && doc.message.contains(&r.key)
                    }) {
                        self.key = row.key.clone();
                    }
                }
                self.status = doc.message.clone();
                self.snapshot = Some(Arc::new(doc));
            }
            Err(e) => {
                // A failed refresh must never leave an older activation on screen.
                if self.native.is_some() || self.project_mode {
                    self.snapshot = None;
                }
                self.status = format!("Blocked  /  {e}");
            }
        }
        self.select_pending = false;
    }
    fn dispatch(&mut self, ctx: &Context, action: Action) {
        if self.receiver.is_some() {
            return;
        }
        self.loading = false;
        self.checking = matches!(action, Action::Check);
        self.select_pending = matches!(action, Action::Stage(_) | Action::Compose(_));
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        self.status = if self.checking {
            "Checking skill sources…"
        } else {
            "Reading the local library…"
        }
        .into();
        let work = self.work_session.clone();
        let project_mode = self.project_mode;
        let (source, ctx, native) = (self.source.clone(), ctx.clone(), self.native.clone());
        thread::spawn(move || {
            let result = source.execute(action).map(|mut doc| {
                if project_mode {
                    doc.items.retain(|r| r.scope != "learned");
                    doc.learned_note =
                        "Start a project session to read its approved lessons.".into();
                    if let Some(s) = work {
                        match s.learned() {
                            Ok(rows) => {
                                doc.learned_note.clear();
                                doc.items.extend(rows);
                            }
                            Err(e) => doc.learned_note = format!("Rust lessons unavailable. {e}"),
                        }
                    }
                } else if let Some(cli) = native {
                    doc.items.retain(|r| r.scope != "learned");
                    match cli.learned_records() {
                        Ok(rows) => {
                            doc.learned_note.clear();
                            doc.items.extend(rows);
                        }
                        Err(e) => doc.learned_note = format!("Rust lessons unavailable. {e}"),
                    }
                }
                doc
            });
            let _ = tx.send(result);
            ctx.request_repaint()
        });
    }
    pub fn startup(&mut self, ui: &Ui, body: &mut Rect) -> bool {
        let r = rect(body.left() + 13., body.top() + 8., body.width() - 26., 41.);
        fill(ui, r, Color32::from_gray(14));
        frame(ui, r, DIM);
        icon(
            ui.painter(),
            pos2(r.left() + 20., r.center().y),
            18.,
            Icon::Layers,
            WHITE,
        );
        left(
            ui,
            rect(r.left() + 39., r.top(), r.width() - 214., r.height()),
            "Check all skills for updates?",
            13.5,
            WHITE,
        );
        let show = button(
            ui,
            rect(r.right() - 162., r.top() + 6., 85., 29.),
            "skills-offer",
            "Review",
            true,
            true,
        );
        if button(
            ui,
            rect(r.right() - 70., r.top() + 6., 63., 29.),
            "skip-offer",
            "Later",
            true,
            false,
        ) {
            self.offer = false
        }
        body.min.y += 53.;
        show
    }
    fn choose(&mut self, idx: usize) {
        self.tab = idx;
        self.key.clear();
        self.query.clear();
    }
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, active_lesson: bool, idle: bool) -> Option<Page> {
        let ctx = ui.ctx().clone();
        if self.loading && self.receiver.is_none() {
            self.dispatch(&ctx, Action::List)
        }
        let available = self.receiver.is_none();
        let snapshot = self.snapshot.clone();
        let k = (r.width() / 1095.).clamp(0.82, 1.15);
        let pad = (25. * k).round();
        let x = r.left() + pad;
        let end = r.right() - pad;
        let width = end - x;
        let top = r.top() + 14.;
        let h = 33.;
        let nav = rect(x, top, 31., h);
        if tap(ui, nav, "skill-home", "Back to session", true).clicked() {
            return Some(Page::Sessions);
        }
        icon(ui.painter(), nav.center(), 20., Icon::Back, WHITE);
        bold(ui, rect(x + 43., top, width - 413., h), "SKILLS", 21. * k);
        for (i, (name, w)) in [("New skill", 94.), ("Import", 77.), ("Check all", 103.)]
            .into_iter()
            .enumerate()
        {
            let right = end - [198., 112., 0.][i];
            if button(
                ui,
                rect(right - w, top, w, h),
                name,
                name,
                available,
                i == 2,
            ) {
                match i {
                    0 => self.popup = Some(Popup::New),
                    1 => self.popup = Some(Popup::Import),
                    _ => self.dispatch(&ctx, Action::Check),
                }
            }
        }
        let sync = rect(end - 339., top, 36., h);
        if tap(
            ui,
            sync,
            "reload-library",
            "Refresh local records",
            available,
        )
        .on_hover_text("Refresh local records")
        .clicked()
        {
            self.dispatch(&ctx, Action::List)
        }
        icon(ui.painter(), sync.center(), 19., Icon::History, WHITE);
        rule(ui, x, end, top + 46.);
        let tabs_y = top + 53.;
        let tabs_h = 42.;
        let mut a = x;
        for (idx, (scope, name)) in TABS.iter().enumerate() {
            let w = width * [0.245, 0.37, 0.385][idx];
            let cell = rect(a, tabs_y, w, tabs_h);
            let selected = idx == self.tab;
            if selected {
                fill(ui, cell, Color32::from_gray(24));
                fill(ui, rect(a, cell.bottom() - 2., w, 2.), WHITE)
            }
            let resp = tap(ui, cell, ("scope", idx), name, true);
            let count = snapshot
                .as_ref()
                .map(|s| {
                    s.items
                        .iter()
                        .filter(|r| r.scope == *scope)
                        .count()
                        .to_string()
                })
                .unwrap_or_else(|| "—".into());
            mid(
                ui,
                cell,
                &format!("{name}   {count}"),
                (15. * k).max(12.5),
                if selected { WHITE } else { SUB },
            );
            if resp.clicked() {
                self.choose(idx)
            }
            a += w;
        }
        let foot = r.bottom() - 56.;
        let body_y = tabs_y + tabs_h + 15.;
        let split = x + (width * 0.425).round();
        let list_width = split - x - 15.;
        let search = rect(x, body_y, list_width, 35.);
        frame(ui, search, LINE);
        ui.put(
            search.shrink2(vec2(10., 4.)),
            TextEdit::singleline(&mut self.query)
                .font(mono(14.))
                .frame(false)
                .hint_text("Search this section…")
                .char_limit(100),
        );
        divider(ui, split, body_y, foot - 12.);
        rule(ui, x, end, foot);
        let status = rect(x, foot + 9., width - 279., 36.);
        left(ui, status, &self.status, 12.4, SUB);
        ui.interact(status, ui.id().with("source-status"), Sense::hover())
            .on_hover_text(&self.status);
        let online = snapshot.as_ref().is_some_and(|s| s.online);
        if button(
            ui,
            rect(end - 260., foot + 12., 126., 30.),
            "network",
            if online {
                "Metadata on"
            } else {
                "Offline only"
            },
            available,
            false,
        ) {
            self.popup = Some(Popup::Settings)
        }
        let updates = snapshot
            .as_ref()
            .map(|s| s.updates().count())
            .unwrap_or_default();
        if button(
            ui,
            rect(end - 124., foot + 12., 124., 30.),
            "review-updates",
            &format!("Review all {updates}"),
            updates > 0 && available,
            updates > 0,
        ) {
            if let Some(doc) = snapshot.as_ref() {
                self.popup = Some(Popup::Review(
                    doc.updates().cloned().collect(),
                    doc.batch.clone().unwrap_or_default(),
                ));
            }
        }
        let mut to = None;
        let area = rect(
            x,
            search.bottom() + 9.,
            list_width,
            foot - search.bottom() - 20.,
        );
        let details = rect(split + 21., body_y, end - split - 21., foot - body_y - 12.);
        if let Some(doc) = snapshot.as_deref() {
            let rows = doc
                .selected(TABS[self.tab].0, &self.query)
                .collect::<Vec<_>>();
            if !rows.iter().any(|r| r.key == self.key) {
                self.key = rows.first().map(|r| r.key.clone()).unwrap_or_default()
            }
            let mut selected = self.key.clone();
            scroll_child(
                ui,
                area,
                ("skills-list", self.tab, self.query.as_str()),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    let n = (area.height() / 66.).round().max(1.);
                    let entry_height = (area.height() / n).clamp(59., 74.);
                    for row in &rows {
                        let (cell, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), entry_height),
                            Sense::hover(),
                        );
                        let checked = row.key == self.key;
                        if checked {
                            fill(ui, cell, Color32::from_gray(27));
                            fill(ui, rect(cell.left(), cell.top(), 3., cell.height()), WHITE);
                        }
                        let res = tap(
                            ui,
                            cell,
                            ("skill", &row.key),
                            &format!("{} · {}", row.document.title, row.state),
                            true,
                        );
                        let a = cell.left() + 12.;
                        let title = rect(a, cell.top() + 7., cell.width() - 23., 26.);
                        label(
                            ui,
                            title,
                            &row.document.title,
                            sans(16.5),
                            WHITE,
                            Align::Min,
                        );
                        let meta = rect(a, cell.top() + 34., cell.width() - 24., 22.);
                        let state = if row.pending.is_some() {
                            &row.state
                        } else if row.locked && row.scope != "learned" {
                            "Pinned"
                        } else {
                            &row.state
                        };
                        let version = format!("v{}", row.document.version);
                        left(
                            ui,
                            rect(meta.left(), meta.top(), meta.width() - 103., meta.height()),
                            &version,
                            12.5,
                            SUB,
                        );
                        right(
                            ui,
                            rect(meta.right() - 106., meta.top(), 106., meta.height()),
                            state,
                            12.3,
                            if row.pending.is_some() { WHITE } else { SUB },
                        );
                        rule(ui, cell.left(), cell.right(), cell.bottom());
                        if res.clicked() {
                            selected = row.key.clone()
                        }
                    }
                    if rows.is_empty() {
                        ui.add_space(16.);
                        caption(ui, "NO MATCHING SKILLS");
                    }
                },
            );
            self.key = selected;
            if let Some(row) = rows.iter().find(|r| r.key == self.key) {
                scroll_child(
                    ui,
                    details,
                    ("skill-selected", &row.key, &row.sha256),
                    |ui| {
                        to = self.inspect(ui, row, available && idle, active_lesson);
                    },
                );
            } else {
                scroll_child(ui, details, "skill-empty", |ui| {
                    ui.heading(if self.query.is_empty() {
                        ["No built-ins", "Your own references", "Project lessons"][self.tab]
                    } else {
                        "No matches"
                    });
                    ui.label(if !self.query.is_empty(){"Try another title, source or keyword."}
                        else if self.tab==2&&!doc.learned_note.is_empty(){&doc.learned_note}
                        else if self.tab==2{"The verifier and a human must approve a lesson before it appears here. Inspect the project evidence in Knowledge."}
                        else{"Write a checklist with New skill or import a local JSON or SKILL.md file. Review the text before approving it. Personal additions start disabled."});
                    if self.tab == 2 && ui.button("Open knowledge").clicked() {
                        to = Some(Page::Knowledge);
                    }
                });
            }
        } else {
            mid(ui, area, "LOCAL LIBRARY", 15., SUB);
            scroll_child(ui, details, "library-wait", |ui| {
                ui.label(&self.status);
            });
        }
        self.modal(&ctx, snapshot.as_deref(), available);
        to
    }

    fn inspect(
        &mut self,
        ui: &mut Ui,
        row: &Record,
        enabled: bool,
        active_lesson: bool,
    ) -> Option<Page> {
        let d = &row.document;
        let lesson = row.scope == "learned";
        let mut to = None;
        caption(ui, format!("{}    /    v{}", row.key, d.version));
        ui.label(RichText::new(&d.title).size(23.).strong());
        ui.label(RichText::new(&d.summary).size(16.));
        ui.add_space(1.);
        ui.horizontal_wrapped(|ui| {
            if lesson {
                if ui.button("Knowledge").clicked() {
                    to = Some(Page::Knowledge)
                }
                if ui.button("Evidence").clicked() {
                    to = Some(Page::Evaluations)
                }
            } else {
                if let (Some(_), Some(token)) = (&row.pending, &row.approval) {
                    if ui
                        .add_enabled(enabled, Button::new("Review change"))
                        .clicked()
                    {
                        self.popup = Some(Popup::Review(vec![row.clone()], token.clone()))
                    }
                    if ui.add_enabled(enabled, Button::new("Dismiss")).clicked() {
                        self.popup = Some(Popup::Confirm(Box::new(row.clone()), Change::Dismiss))
                    }
                }
                if row.state != "Review install" {
                    let actions = [
                        (
                            if row.enabled { "Disable" } else { "Enable" },
                            if row.enabled {
                                Change::Disable
                            } else {
                                Change::Enable
                            },
                            true,
                        ),
                        (
                            if row.locked { "Unpin" } else { "Pin" },
                            if row.locked {
                                Change::Unpin
                            } else {
                                Change::Pin
                            },
                            row.pending.is_none(),
                        ),
                        (
                            "Roll back",
                            Change::Rollback,
                            row.previous.is_some() && !row.locked && row.pending.is_none(),
                        ),
                        (
                            "Remove",
                            Change::Remove,
                            row.scope == "installed" && row.pending.is_none(),
                        ),
                    ];
                    for (name, kind, visible) in actions {
                        if visible && ui.add_enabled(enabled, Button::new(name)).clicked() {
                            self.popup = Some(Popup::Confirm(Box::new(row.clone()), kind));
                        }
                    }
                }
            }
        });
        if lesson {
            caption(
                ui,
                if active_lesson && row.key == "learned/retry-bounds" {
                    "Manage rollback in Knowledge."
                } else {
                    "Changes use the original project gate."
                },
            );
        }
        ui.separator();
        let padding = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 4.;
        field(
            ui,
            "Status",
            &if row.pending.is_some() && row.state != "Review install" {
                format!(
                    "{} · {}",
                    if row.enabled { "Enabled" } else { "Disabled" },
                    row.state
                )
            } else {
                row.state.clone()
            },
        );
        field(ui, "Source", &d.source);
        field(ui, "License", &d.license);
        let pin = if d.pin.len() > 20 {
            format!("{}…", &d.pin.chars().take(16).collect::<String>())
        } else {
            d.pin.clone()
        };
        field(ui, "Pin", &pin);
        ui.horizontal_wrapped(|ui| {
            ui.allocate_ui(vec2(90., 18.), |ui| {
                ui.set_min_width(90.);
                caption(ui, "SHA-256");
            });
            ui.label(
                RichText::new(format!("{}…", &row.sha256[..16]))
                    .monospace()
                    .size(13.5),
            );
            if ui.button("Details").clicked() {
                self.popup = Some(Popup::Provenance(Box::new(d.clone())))
            }
        });
        ui.spacing_mut().item_spacing.y = padding;
        ui.separator();
        caption(
            ui,
            if lesson {
                "PROJECT EVIDENCE"
            } else if row.scope == "installed" {
                "PERSONAL REFERENCE   /   UNTRUSTED TEXT"
            } else {
                "CHECKLIST   /   REFERENCE ONLY"
            },
        );
        for line in d.body.lines() {
            if let Some(text) = line.strip_prefix("- [ ] ") {
                ui.horizontal_top(|ui| {
                    let (mark, _) = ui.allocate_exact_size(vec2(16., 20.), Sense::hover());
                    frame(
                        ui,
                        Rect::from_center_size(mark.center(), Vec2::splat(9.)),
                        LINE,
                    );
                    ui.add(
                        Label::new(RichText::new(text).size(15.3))
                            .wrap()
                            .selectable(true),
                    );
                });
            } else {
                ui.add(
                    Label::new(RichText::new(line).size(15.3))
                        .wrap()
                        .selectable(true),
                );
            }
        }
        to
    }

    fn modal(&mut self, ctx: &Context, s: Option<&Snapshot>, available: bool) {
        let Some(mut popup) = self.popup.take() else {
            return;
        };
        let mut cancel = false;
        let mut action = None;
        let dialog = Modal::new(Id::new("skill-review")).frame(
            Frame::window(&ctx.style())
                .inner_margin(19)
                .stroke(Stroke::new(1., LINE)),
        );
        let render_dialog = |ui: &mut Ui| {
            ui.set_width((ctx.screen_rect().width() - 94.).clamp(320., 640.));
            ui.spacing_mut().item_spacing = vec2(11., 10.);
            let max = (ctx.screen_rect().height() - 225.).clamp(130., 520.);
            let mut accept = None;
            match &mut popup {
                Popup::Import => {
                    ui.heading("Import a personal skill");
                    ui.label("Choose an absolute local path to a plain JSON document or simple SKILL.md file. Only the document is read. No folders, scripts or dependencies are imported.");
                    ui.add(
                        TextEdit::singleline(&mut self.path)
                            .font(mono(14.))
                            .hint_text("Full local file path")
                            .char_limit(1000)
                            .desired_width(f32::INFINITY),
                    );
                    caption(ui, "Staged for review · maximum 12 KiB · no activation");
                    accept = Some((
                        "Stage for review",
                        Action::Stage(PathBuf::from(self.path.trim())),
                    ));
                }
                Popup::New => {
                    ui.heading("New personal skill");
                    ScrollArea::vertical().id_salt("compose").max_height(max).show(ui,|ui|{
                        ui.label("Describe a narrow task. Include boundaries, an example and a way to check the result. Avoid sensitive or executable text.");
                        for (name,field,n) in [
                            ("ID (lowercase)",&mut self.draft.id,48),("Title",&mut self.draft.title,88),
                            ("Summary",&mut self.draft.summary,200),("Version",&mut self.draft.version,24),("License",&mut self.draft.license,60)]{
                            ui.horizontal(|ui|{
                                ui.allocate_ui(vec2(136.,20.),|ui|{ui.set_min_width(136.);caption(ui,name)});
                                ui.add(TextEdit::singleline(field).desired_width(f32::INFINITY).char_limit(n));
                            });
                        }
                        caption(ui,"REFERENCE TEXT   /   4 KiB MAX");
                        ui.add(TextEdit::multiline(&mut self.draft.body).desired_rows(6).desired_width(f32::INFINITY).char_limit(4096));
                    });
                    accept = Some(("Stage for review", Action::Compose(self.draft.clone())));
                }
                Popup::Settings => {
                    ui.heading("Update sources");
                    let online = s.is_some_and(|v| v.online);
                    ScrollArea::vertical().id_salt("source-review").max_height(max).show(ui,|ui|{
                        ui.label("Check all compares bundled versions and matching JSON files in your private inbox. Put a new version there as <skill-id>.json. Review and approval are always separate.");
                        field(ui,"Inbox",&self.source.home.join("skill-library/inbox").display().to_string());
                        ui.separator();
                        ui.label("Optional GitHub checks read only the latest commit IDs for these two repositories when you select Check all. They send no project files or model requests. A new commit requires a separately reviewed adaptation.");
                        for name in ["wshobson/agents","miqdadbadjuber/anti-slop"]{
                            ui.monospace(name);
                            let state=s.and_then(|v|v.sources.get(name));
                            let result=match state{
                                Some(st) if st.state=="checked"=>{
                                    let moved=s.is_some_and(|v|v.items.iter().any(|r|r.document.source==name&&r.document.pin!=st.pin));
                                    format!("{}   /   {}",&st.pin[..12],if moved{"Upstream changed · review required"}else{"Matches the bundled pin"})
                                }
                                Some(_)=>"Offline · upstream unverified".into(),
                                _=>"No cached result".into()
                            };
                            caption(ui,result);
                        }
                        if let Some(v)=s.filter(|s|s.checked>0){
                            let elapsed=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs().saturating_sub(v.checked);
                            caption(ui,format!("Last metadata check {} minutes ago",elapsed/60));
                        }
                        ui.label("The check has a five-second limit. Successful results are cached for six hours, unavailable results for 15 minutes. Offline mode prevents network requests.");
                    });
                    accept = Some((
                        if online {
                            "Use offline only"
                        } else {
                            "Allow metadata checks"
                        },
                        Action::Network(!online),
                    ));
                }
                Popup::Review(rows, token) => {
                    ui.heading(format!(
                        "Review {} change{}",
                        rows.len(),
                        if rows.len() == 1 { "" } else { "s" }
                    ));
                    ui.label("Approval saves the proposed text. Each skill stays off until you enable it. No scripts or model calls will run.");
                    ScrollArea::vertical()
                        .id_salt(("review-doc", &token))
                        .max_height(max)
                        .show(ui, |ui| {
                            for r in rows {
                                let Some(new) = &r.pending else { continue };
                                ui.separator();
                                ui.monospace(&r.key);
                                if let Some(summary) = r.review_summary() {
                                    caption(ui, summary);
                                }
                                if r.state != "Review install" {
                                    CollapsingHeader::new(format!(
                                        "Inspect current v{}",
                                        r.document.version
                                    ))
                                    .id_salt(("current", &r.key, &r.approval))
                                    .show(ui, |ui| show_document(ui, &r.document));
                                }
                                caption(ui, format!("PROPOSED   /   v{}", new.version));
                                show_document(ui, new);
                            }
                        });
                    accept = Some(("Approve and keep off", Action::Approve(token.clone())));
                }
                Popup::Confirm(r, change) => {
                    let (command,explain)=match change{
                        Change::Enable=>("Enable","Make this checklist available to explicit reference requests. Its contents remain untrusted data."),
                        Change::Disable=>("Disable","Keep the document, but exclude it from active reference requests."),
                        Change::Pin=>("Pin","Hold the current version. Update scans will skip it."),
                        Change::Unpin=>("Unpin","Allow update scans to propose changes. Approval is still required."),
                        Change::Rollback=>("Roll back","Restore the previous version, pin it and leave it disabled. This consumes the saved rollback."),
                        Change::Dismiss=>("Dismiss","Discard the staged version. Keep any current version unchanged."),
                        Change::Remove=>("Remove","Permanently remove this personal copy and its saved rollback version. The source file stays in place."),
                    };
                    ui.heading(format!("{command} skill"));
                    ui.label(explain);
                    ScrollArea::vertical()
                        .id_salt(("skill-action", &r.key))
                        .max_height(max)
                        .show(ui, |ui| {
                            ui.monospace(&r.key);
                            let d = match change {
                                Change::Rollback => r.previous.as_ref().unwrap_or(&r.document),
                                Change::Dismiss => r.pending.as_ref().unwrap_or(&r.document),
                                _ => &r.document,
                            };
                            show_document(ui, d);
                        });
                    let hash = if *change == Change::Dismiss {
                        r.approval.clone().unwrap_or_default()
                    } else {
                        r.sha256.clone()
                    };
                    accept = Some((
                        command,
                        Action::Set {
                            key: r.key.clone(),
                            change: *change,
                            expect: hash,
                        },
                    ));
                }
                Popup::Provenance(doc) => {
                    ui.heading("Source and integrity");
                    ScrollArea::vertical().id_salt(("document-source",&doc.id)).max_height(max).show(ui,|ui|{
                        field(ui,"Source",&doc.source);field(ui,"Version",&doc.version);field(ui,"Pin",&doc.pin);
                        field(ui,"SHA-256",&doc.sha256());
                        if !doc.path.is_empty(){field(ui,"File",&doc.path);field(ui,"Upstream",&doc.upstream_sha256)}
                        field(ui,"License",&doc.license);
                        if let Ok(c)=kryzz_skills::catalog(){
                            if let Some(text)=c.mit_licenses.get(&doc.source){ui.separator();ui.label(text);}
                        }
                        ui.label("The document digest covers the local text and its metadata. Upstream digests identify the original files used for a curated adaptation.");
                    });
                }
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if accept.is_some() { "Cancel" } else { "Close" })
                    .clicked()
                {
                    cancel = true
                }
                if let Some((name, op)) = accept {
                    if ui.add_enabled(available, Button::new(name)).clicked() {
                        action = Some(op)
                    }
                }
            });
        };
        let response = dialog.show(ctx, render_dialog);
        if let Some(op) = action {
            self.dispatch(ctx, op)
        } else if !cancel && !response.should_close() {
            self.popup = Some(popup)
        }
    }
}

fn show_document(ui: &mut Ui, d: &Skill) {
    ui.label(RichText::new(&d.title).strong());
    ui.label(&d.summary);
    field(ui, "Version", &d.version);
    field(ui, "Source", &d.source);
    field(ui, "License", &d.license);
    field(ui, "Pin", &d.pin);
    field(ui, "SHA-256", &d.sha256());
    Frame::new()
        .fill(Color32::from_gray(20))
        .inner_margin(11.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(
                Label::new(RichText::new(&d.body).monospace().size(13.5))
                    .selectable(true)
                    .wrap(),
            )
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accesskit_names_the_tabs_actions_and_real_library_records() {
        let dir = tempfile::tempdir().unwrap();
        let cli = Cli {
            runtime: Default::default(),
            root: None,
            home: dir.path().to_owned(),
            project: "ui-test".into(),
        };
        let mut view = LibraryView::new(&cli);
        view.source.home = cli.home.clone();
        view.loading = false;
        view.snapshot = Some(Arc::new(
            view.source
                .execute(Action::Compose(Draft::template()))
                .unwrap(),
        ));
        for size in [vec2(700., 590.), vec2(980., 700.), vec2(1320., 826.)] {
            let ctx = Context::default();
            ctx.enable_accesskit();
            crate::style(&ctx);
            for (tab, extra) in [
                (0, "Plan a change"),
                (1, "Review change"),
                (2, "Open knowledge"),
            ] {
                view.choose(tab);
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                let response = ctx.run(input, |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        let r = ui.max_rect();
                        let _ = view.ui(ui, r, false, true);
                    });
                });
                let tree = response.platform_output.accesskit_update.unwrap();
                let labels: Vec<_> = tree
                    .nodes
                    .iter()
                    .filter_map(|(_, n)| n.label().or_else(|| n.value()))
                    .collect();
                for name in [
                    "Built-in",
                    "Installed by you",
                    "Learned by Kryzz",
                    "Import",
                    "New skill",
                    "Check all",
                    "Offline only",
                    extra,
                ] {
                    assert!(
                        labels.iter().any(|value| value.contains(name)),
                        "Missing {name} at {size:?} in {labels:?}"
                    );
                }
            }
        }
    }
}
