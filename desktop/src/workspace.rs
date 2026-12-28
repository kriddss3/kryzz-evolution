use crate::{
    app::{Dialog, Page, Workbench},
    catalog::ROLES,
    paint::*,
};
use eframe::egui::*;

const NAV: [(Page, Icon); 7] = [
    (Page::Projects, Icon::Folder),
    (Page::Sessions, Icon::Shell),
    (Page::Knowledge, Icon::Book),
    (Page::Skills, Icon::Layers),
    (Page::Evaluations, Icon::Checks),
    (Page::Providers, Icon::Nodes),
    (Page::Settings, Icon::Gear),
];

#[derive(Clone, Copy)]
struct LayoutSpec {
    side: Rect,
    bar: Rect,
    main: Rect,
    agent: Option<Rect>,
    k: f32,
}
impl LayoutSpec {
    fn new(screen: Rect) -> Self {
        let (w, h) = (screen.width(), screen.height());
        let k = (w / 1584.).min(h / 990.).clamp(0.77, 1.28);
        let sidebar = if w >= 1170. {
            (w * 0.17).min(316.).round()
        } else {
            56.
        };
        let rail = if w >= 900. {
            (w * 0.305).clamp(302., 556.).round()
        } else {
            0.
        };
        let top = (55. * k).round();
        let (x, y) = (screen.left(), screen.top());
        Self {
            side: rect(x, y, sidebar, h),
            bar: rect(x + sidebar, y, w - sidebar, top),
            main: rect(x + sidebar, y + top, w - sidebar - rail, h - top),
            agent: (rail > 0.).then(|| rect(screen.right() - rail, y + top, rail, h - top)),
            k,
        }
    }
}

impl Workbench {
    pub fn workspace(&mut self, ui: &mut Ui) {
        let l = LayoutSpec::new(ui.max_rect());
        let ctx = ui.ctx().clone();
        self.sidebar(ui, l.side, l.k, l.agent.is_none());
        self.bar(ui, l.bar, l.k);
        if self.page == Page::Skills {
            let whole = Rect::from_min_max(l.main.min, ui.max_rect().max);
            let home = self.library.ui(ui, whole, self.data.active(), self.idle());
            if let Some(page) = home {
                self.visit(page)
            }
            return;
        }
        if let Some(r) = l.agent {
            divider(ui, r.left(), r.top(), r.bottom());
            self.agents(ui, r, l.k);
        }
        let mut body = l.main;
        if let Some(message) = self.blocked.clone().or_else(|| self.notice.clone()) {
            let error = self.blocked.is_some();
            let banner = rect(body.left() + 8., body.top() + 6., body.width() - 16., 48.);
            frame(ui, banner, if error { WHITE } else { LINE });
            ui.painter().with_clip_rect(banner).text(
                banner.left_center() + vec2(10., 0.),
                Align2::LEFT_CENTER,
                if error { "!" } else { "i" },
                mono(18.),
                WHITE,
            );
            let mut msg = ui.new_child(UiBuilder::new().max_rect(rect(
                banner.left() + 30.,
                banner.top() + 4.,
                banner.width() - 111.,
                40.,
            )));
            msg.set_clip_rect(msg.max_rect());
            msg.add(Label::new(RichText::new(message.clone()).size(14.)).wrap())
                .on_hover_text(message);
            if button(
                ui,
                rect(banner.right() - 75., banner.top() + 9., 67., 30.),
                "dismiss",
                "Close",
                true,
                false,
            ) {
                self.blocked = None;
                self.notice = None
            }
            body.min.y += 60.;
        }
        if self.page == Page::Agents && l.agent.is_some() {
            self.visit(Page::Sessions)
        }
        if self.page == Page::Sessions
            && self.library.offer
            && self.idle()
            && self.blocked.is_none()
            && self.notice.is_none()
            && self.library.startup(ui, &mut body)
        {
            self.visit(Page::Skills);
        }
        if self.page == Page::Sessions {
            self.session(ui, body, l.k);
        } else if self.page == Page::Agents {
            self.agents(ui, body, l.k);
        } else {
            self.details(ui, body, l.k);
        }
        if l.main.height() < 421. && self.page == Page::Sessions && ctx.zoom_factor() > 1. {
            // Keep the minimum native window usable after extreme zoom.
            ctx.set_zoom_factor((ctx.zoom_factor() * 0.94).max(1.));
        }
    }

    fn sidebar(&mut self, ui: &Ui, r: Rect, k: f32, hidden_agents: bool) {
        let small = r.width() < 100.;
        let center = r.center().x;
        let x = r.left();
        divider(ui, r.right(), r.top(), r.bottom());
        let logo_r = rect(x + 17. * k, r.top() + 18. * k, r.width() - 34. * k, 41. * k);
        logo(ui, logo_r, small);
        let mut y = r.top() + if small { 82. * k } else { 102. * k };
        let row_h = (56. * k).min(r.height() * 0.065).max(34.);
        let mut menu = NAV.to_vec();
        if hidden_agents {
            menu.push((Page::Agents, Icon::Triad))
        }
        for (page, i) in menu {
            let row = rect(x + 6., y, r.width() - 12., row_h - 2.);
            if page == self.page {
                fill(ui, row, Color32::from_gray(34));
                fill(
                    ui,
                    rect(row.left(), row.top(), 3.5 * k, row.height()),
                    WHITE,
                );
            }
            let res = tap(ui, row, ("nav", page as u8), page.title(), true);
            icon(
                ui.painter(),
                pos2(if small { center } else { x + 45. * k }, row.center().y),
                24. * k,
                i,
                WHITE,
            );
            if !small {
                left(
                    ui,
                    rect(x + 85. * k, y, r.width() - 91. * k, row.height()),
                    page.title(),
                    20.2 * k,
                    WHITE,
                )
            }
            if res.clicked() {
                self.visit(page)
            }
            if small {
                res.on_hover_text(page.title());
            }
            y += row_h;
        }
        y += 19. * k;
        let gap = if small { 10. } else { 23. * k };
        rule(ui, x + gap, r.right() - gap, y);
        y += 10. * k;
        if !small {
            bold(
                ui,
                rect(x + gap, y, r.width() - 2. * gap, 39. * k),
                "RECENT",
                20. * k,
            );
            y += 46. * k;
        }
        for (idx, (page, i, name)) in [
            (Page::Sessions, Icon::History, "Retry policy"),
            (Page::Receipts, Icon::File, "Run receipt"),
            (Page::Audit, Icon::File, "Audit log"),
        ]
        .iter()
        .enumerate()
        {
            if idx == 1 && self.data.run.is_null() {
                continue;
            }
            if y + row_h > r.bottom() - 64. * k {
                break;
            }
            let row = rect(x + 6., y, r.width() - 12., row_h * 0.86);
            let res = tap(ui, row, ("recent", idx), name, true);
            icon(
                ui.painter(),
                pos2(if small { center } else { x + 45. * k }, row.center().y),
                21. * k,
                *i,
                WHITE,
            );
            if !small {
                left(
                    ui,
                    rect(x + 80. * k, y, r.width() - 85. * k, row.height()),
                    name,
                    18. * k,
                    WHITE,
                )
            }
            if res.clicked() {
                self.visit(*page);
                self.receipt = 0
            }
            if small {
                res.on_hover_text(*name);
            }
            y += row_h * 0.86;
        }
        let y = r.bottom() - 60. * k;
        rule(ui, x + gap, r.right() - gap, y);
        let footer = rect(x + 6., y + 4., r.width() - 12., r.bottom() - y - 8.);
        let res = tap(ui, footer, "about", self.cli.core().label(), true);
        icon(
            ui.painter(),
            pos2(if small { center } else { x + 38. * k }, footer.center().y),
            20. * k,
            Icon::Dot,
            WHITE,
        );
        if !small {
            left(
                ui,
                rect(
                    x + 60. * k,
                    footer.top(),
                    r.width() - 65. * k,
                    footer.height(),
                ),
                self.cli.core().label(),
                17. * k,
                WHITE,
            )
        }
        if res.clicked() {
            self.visit(Page::Settings)
        }
        res.on_hover_text("Select core in Settings · offline fixture only");
    }

    fn bar(&mut self, ui: &Ui, r: Rect, k: f32) {
        let ctx = ui.ctx();
        let tight = r.width() < 870.;
        rule(ui, r.left(), r.right(), r.bottom());
        let gap = if tight { 6. } else { 16. * k };
        let action_w = if tight { 98. } else { 139. * k };
        let stop_w = if tight { 72. } else { 104. * k };
        let stop = rect(
            r.right() - stop_w - gap,
            r.top() + 6. * k,
            stop_w,
            r.height() - 12. * k,
        );
        let start = rect(
            stop.left() - gap - action_w,
            stop.top(),
            action_w,
            stop.height(),
        );
        let bounds = start.left() - gap;
        let w = bounds - r.left();
        let mut x = r.left();
        let model = self.data.routes["build"]["model"]
            .as_str()
            .unwrap_or("Routes")
            .to_string();
        let branch = self.branch.clone().unwrap_or_else(|| {
            if self.cli.is_native() {
                "Rust preview".into()
            } else {
                "No branch".into()
            }
        });
        let items = [
            (
                Icon::Folder,
                self.cli.project.clone(),
                0.24,
                "Open desktop projects",
            ),
            (
                Icon::Branch,
                branch,
                0.24,
                if self.cli.is_native() {
                    "Rust preview and fixture pin"
                } else {
                    "Source branch and fixture pin"
                },
            ),
            (Icon::Triad, model, 0.24, "Configure app model presets"),
            (
                Icon::Dot,
                if tight {
                    "0 live".into()
                } else {
                    "0 live calls".into()
                },
                0.28,
                "Offline limit and app budgets",
            ),
        ];
        for (i, (ic, name, fraction, hint)) in items.into_iter().enumerate() {
            let cell = rect(x, r.top() + 3., w * fraction, r.height() - 6.);
            let res = tap(ui, cell, ("bar", i), hint, true);
            let padding = if tight { 7. } else { 24. * k };
            let mut offset = padding;
            if i != 3 && (!tight || cell.width() > 90.) {
                icon(
                    ui.painter(),
                    pos2(x + padding + 12. * k, cell.center().y),
                    23. * k,
                    ic,
                    WHITE,
                );
                offset += 36. * k;
            }
            let arrow_w = if i == 0 || i == 2 { 21. * k } else { 0. };
            let text_r = rect(
                x + offset,
                cell.top(),
                cell.width() - offset - padding - arrow_w,
                cell.height(),
            );
            left(ui, text_r, &name, if tight { 13. } else { 17.2 * k }, WHITE);
            if arrow_w > 0. {
                arrow(
                    ui.painter(),
                    pos2(cell.right() - padding - 4. * k, cell.center().y),
                    true,
                    5. * k,
                    WHITE,
                )
            }
            if i == 3 && !tight {
                let end = cell.right() - padding;
                let start = text_r.left() + 144. * k;
                if end - start > 40. {
                    let b = rect(start, cell.center().y - 6. * k, end - start, 12. * k);
                    frame(ui, b, WHITE);
                    for n in 1..5 {
                        divider(
                            ui,
                            start + (end - start) * n as f32 / 5.,
                            b.top(),
                            b.bottom(),
                        )
                    }
                }
            }
            if res.clicked() {
                match i {
                    0 => self.visit(Page::Projects),
                    1 => self.dialog = Some(Dialog::Snapshot),
                    2 => self.role(0),
                    _ => self.visit(Page::Providers),
                }
            }
            res.on_hover_text(hint);
            divider(ui, cell.right(), r.top() + 10. * k, r.bottom() - 10. * k);
            x = cell.right();
        }
        let name = if self.paused() {
            "Continue"
        } else if self.can_pause() {
            "Pause"
        } else {
            self.primary()
        };
        let can = self.idle() || self.can_pause();
        let stop_name = if self.data.stopped() {
            "Stopped"
        } else {
            "Stop"
        };
        let can_stop =
            (!self.idle() || self.data.loaded()) && !self.stopping && !self.data.stopped();
        for (r, key, ic, label, enabled) in [
            (
                start,
                "play",
                if self.can_pause() && !self.paused() {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                name,
                can,
            ),
            (stop, "stop", Icon::Stop, stop_name, can_stop),
        ] {
            let c = if enabled { WHITE } else { DIM };
            let res = tap(ui, r, key, label, enabled);
            frame(ui, r, c);
            let fs = if tight { 12.6 } else { 16. * k };
            let show_icon = r.width() > (label.len() as f32 * fs * 0.61 + 36. * k);
            if show_icon {
                icon(
                    ui.painter(),
                    pos2(r.left() + 19. * k, r.center().y),
                    20. * k,
                    ic,
                    c,
                );
                mid(
                    ui,
                    rect(r.left() + 26. * k, r.top(), r.width() - 29. * k, r.height()),
                    label,
                    fs,
                    c,
                );
            } else {
                mid(ui, r, label, fs, c)
            }
            if enabled && res.clicked() {
                if key == "stop" {
                    self.stop(ctx)
                } else if self.can_pause() {
                    self.pause()
                } else {
                    self.run_primary(ctx)
                }
            }
            if key == "play" && self.can_pause() {
                res.on_hover_text("Pause between CLI stages. A running check can finish.");
            }
        }
    }

    fn session(&mut self, ui: &mut Ui, r: Rect, k: f32) {
        let padding = (r.width() * 0.049).min(43.);
        let x = r.left() + padding;
        let width = r.width() - padding * 2.;
        let y = r.top();
        let bar_h = 47. * k;
        let prompt_h = 50. * k;
        let cmd = rect(
            r.left() + padding * 0.46,
            r.bottom() - prompt_h - 13. * k,
            r.width() - padding * 0.92,
            prompt_h,
        );
        let heading = rect(x, y + 6. * k, width, bar_h - 6. * k);
        cross(ui.painter(), pos2(x - 13. * k, heading.center().y), 7. * k);
        cross(
            ui.painter(),
            pos2(x + width + 13. * k, heading.center().y),
            7. * k,
        );
        let session = self.data.status["runs"].as_array().map_or(0, Vec::len);
        left(
            ui,
            heading.shrink2(vec2(11. * k, 0.)),
            &format!("SESSION / {session:03}"),
            17.6 * k,
            WHITE,
        );
        let mode = if self.data.stopped() {
            "STOPPED"
        } else if self.waiting() {
            "PAUSED"
        } else if self.paused() {
            "PAUSE QUEUED"
        } else if self.cli.is_native() {
            "RUST  /  OFFLINE FIXTURE"
        } else {
            "OFFLINE FIXTURE"
        };
        right(ui, heading.shrink2(vec2(9. * k, 0.)), mode, 14.5 * k, SUB);
        rule(ui, x, x + width, y + bar_h);
        let scale = (r.height() / 932.).clamp(0.61, 1.24).min(k);
        let title = rect(x, y + bar_h + 2., width, 59. * scale);
        label(ui, title, "Retry policy", sans(32. * k), WHITE, Align::Min);
        ui.painter().text(
            title.left_center() + vec2(1., 0.),
            Align2::LEFT_CENTER,
            "Retry policy",
            sans(32. * k),
            WHITE,
        );
        let id = self.data.run["id"].as_str().unwrap_or("retry-v1");
        let key = rect(
            title.right() - 170. * k,
            title.top(),
            170. * k,
            title.height(),
        );
        let run = tap(ui, key, "run-id", "Inspect run receipt", true);
        icon(
            ui.painter(),
            pos2(key.left() + 12. * k, key.center().y),
            22. * k,
            Icon::Triad,
            WHITE,
        );
        right(ui, key, id, 16.7 * k, WHITE);
        if run.clicked() {
            self.visit(Page::Receipts);
            self.receipt = 0
        }
        let row = 44. * scale;
        let goal = crate::diff::TASK["goal"].as_str().unwrap_or("");
        let texts = [("TASK", goal), ("KRYZZ", self.reply())];
        for (i, (tag, msg)) in texts.into_iter().enumerate() {
            let yy = title.bottom() + i as f32 * row;
            let badge = rect(x, yy + row * 0.21, 77. * k, row * 0.58);
            frame(ui, badge, WHITE);
            mid(ui, badge, tag, 15.8 * k, WHITE);
            let b = rect(badge.right() + 23. * k, yy, width - 100. * k, row);
            let size = (19.6 * k)
                .min(b.width() / (msg.chars().count() as f32 * 0.475))
                .max(13.);
            label(ui, b, msg, sans(size), WHITE, Align::Min);
        }
        let rows = self.data.rows.as_ref().unwrap_or(&self.source_rows);
        let plus = rows.iter().filter(|l| l.sign == '+').count();
        let minus = rows.iter().filter(|l| l.sign == '-').count();
        let changed = plus + minus > 0;
        let delta = rect(x, title.bottom() + 2. * row, width, row);
        let badge = rect(x, delta.top() + 0.2 * row, 93. * k, row * 0.58);
        frame(ui, badge, WHITE);
        mid(
            ui,
            badge,
            if changed { "CHANGES" } else { "SOURCE" },
            15.8 * k,
            WHITE,
        );
        left(
            ui,
            rect(x + 118. * k, delta.top(), 140. * k, row),
            "1 file",
            16. * k,
            WHITE,
        );
        if changed {
            left(
                ui,
                rect(x + 210. * k, delta.top(), 100. * k, row),
                &format!("+{plus}   -{minus}"),
                16. * k,
                WHITE,
            );
        }
        let is_pending = self.data.state() == "eligible";
        if self.data.active() || is_pending {
            let b = rect(
                delta.right() - 125. * k,
                delta.top() + 5. * scale,
                125. * k,
                row - 10. * scale,
            );
            if button(
                ui,
                b,
                "decision",
                if is_pending { "Review" } else { "Rollback" },
                self.idle() && !self.data.stopped(),
                is_pending,
            ) {
                self.dialog = Some(if is_pending {
                    Dialog::Decision
                } else {
                    Dialog::Rollback
                });
            }
        }
        let status = rect(x, cmd.top() - 55. * scale, width, 50. * scale);
        let h = (32. * scale).max(25.);
        let top = delta.bottom() + 6. * scale;
        let end = status.top() - 5. * scale;
        let lesson = self.lesson_open && self.data.proposal["diff"].is_string();
        let extra = if lesson {
            ((end - top) * 0.44).min(150. * k)
        } else {
            0.
        };
        let box_end = end - h - 10. * scale - extra;
        let file = rect(x, top, width, h);
        let sub = rect(
            x,
            if self.code_open {
                box_end + 10. * scale
            } else {
                top + h + 10. * scale
            },
            width,
            h,
        );
        let show_diff = self.data.rows.is_some();
        let state = self.data.state().to_owned();
        let sub_title = if self.data.proposal.is_object() {
            "lesson / retry-bounds"
        } else {
            "checks / retry-v1"
        };
        for (i, b, name, open, summary) in [
            (
                0,
                file,
                "retry_policy.py",
                self.code_open,
                if show_diff { "" } else { "fixture" },
            ),
            (1, sub, sub_title, lesson, state.as_str()),
        ] {
            let res = tap(ui, b, ("file", i), name, true);
            frame(ui, b, LINE);
            arrow(
                ui.painter(),
                pos2(b.left() + 20. * k, b.center().y),
                open,
                6.3 * k,
                WHITE,
            );
            left(
                ui,
                rect(x + 44. * k, b.top(), width - 184. * k, b.height()),
                name,
                16.6 * k,
                WHITE,
            );
            if i == 0 && show_diff {
                right(
                    ui,
                    rect(b.right() - 116. * k, b.top(), 57. * k, h),
                    &format!("+{plus}"),
                    16. * k,
                    GREEN,
                );
                right(
                    ui,
                    rect(b.right() - 57. * k, b.top(), 41. * k, h),
                    &format!("-{minus}"),
                    16. * k,
                    PINK,
                );
            } else {
                right(ui, b.shrink2(vec2(15. * k, 0.)), summary, 14.7 * k, SUB)
            }
            if res.clicked() {
                if i == 0 {
                    self.code_open = !self.code_open
                } else if self.data.proposal.is_object() {
                    self.lesson_open = !self.lesson_open
                } else {
                    self.visit(Page::Evaluations)
                }
            }
        }
        if self.code_open {
            let code = rect(x, file.bottom() - 1., width, box_end - file.bottom() + 1.);
            self.code(ui, code, k);
        }
        if lesson {
            let b = rect(sub.left(), sub.bottom(), sub.width(), extra);
            frame(ui, b, LINE);
            let mut view = ui.new_child(UiBuilder::new().max_rect(b.shrink(7.)));
            view.set_clip_rect(b.shrink(4.));
            ScrollArea::both().id_salt("lesson").show(&mut view, |ui| {
                ui.add(
                    Label::new(
                        RichText::new(self.data.proposal["diff"].as_str().unwrap_or(""))
                            .monospace()
                            .size(13.),
                    )
                    .extend(),
                );
            });
        }
        let check = self.data.checks();
        let count = check.iter().filter(|v| **v).count();
        let time = self.data.run["metrics"]["check_ms"]
            .as_f64()
            .map(|v| format!("   {v:.0} ms"))
            .unwrap_or_default();
        let (msg, ic) = if !check.is_empty() {
            (
                format!("{count}/{} checks passed{time}", check.len()),
                if count == check.len() {
                    Icon::Checks
                } else {
                    Icon::File
                },
            )
        } else {
            ("Checks have not run".to_string(), Icon::File)
        };
        let res = tap(ui, status, "result", "Inspect checks and paired gate", true);
        icon(
            ui.painter(),
            pos2(status.left() + 11. * k, status.center().y),
            22. * k,
            ic,
            WHITE,
        );
        left(
            ui,
            rect(x + 35. * k, status.top(), width - 180. * k, status.height()),
            &msg,
            16.5 * k,
            WHITE,
        );
        right(ui, status, "Evaluations  >", 14. * k, SUB);
        if res.clicked() {
            self.visit(Page::Evaluations)
        }
        self.prompt(ui, cmd, k);
    }

    fn reply(&self) -> &'static str {
        if self.waiting() {
            return "Paused between stages. Continue or stop the run.";
        }
        if self.paused() {
            return "Pause requested. The current stage can finish.";
        }
        if self.data.stopped() {
            return "Project stopped. Inspect the last receipt before resuming.";
        }
        if let Some(p) = self.signal.active {
            return match p {
                crate::bridge::Phase::Build => {
                    "Running the local repair engine and bounded checks."
                }
                crate::bridge::Phase::Critique => {
                    "Reviewing the failed checks for a reusable lesson."
                }
                crate::bridge::Phase::Verify => "Comparing both versions on the same cases.",
            };
        }
        match self.data.state() {
            "eligible" => "The paired checks passed. Review the lesson before activation.",
            "approved" if !self.data.active() => {
                "Lesson disabled. The last run remains available for review."
            }
            "approved" if self.data.run["passed"] == true => {
                "The approved rule fixed both boundaries. All checks passed."
            }
            "approved" => "The lesson is active. Inspect the latest run.",
            "rejected" => "The lesson was rejected. No new rule is active.",
            "proposed" | "evaluating" => {
                "Incomplete evaluation. Inspect the receipt before continuing."
            }
            _ if self.data.run.is_object() => "The last run is available in Evaluations.",
            _ => "Run the local fixture to test a repair. No model is called.",
        }
    }

    fn code(&self, ui: &mut Ui, r: Rect, k: f32) {
        if r.height() < 10. {
            return;
        }
        let rows = self.data.rows.as_ref().unwrap_or(&self.source_rows);
        let top = 5. * k;
        let line_h = ((r.height() - 2. * top) / rows.len() as f32).clamp(15.2, 26. * k);
        let fs = (line_h * 0.812).clamp(12.6, 17.4 * k.max(0.86));
        let gutter = 44. * k;
        let marker = 35. * k;
        let mut child = ui.new_child(UiBuilder::new().max_rect(r.shrink(1.)));
        child.set_clip_rect(r.shrink(1.));
        ScrollArea::both()
            .id_salt((
                "source",
                self.cli.project.clone(),
                self.data.run["id"].as_str(),
            ))
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let text_w =
                    rows.iter().map(|line| line.code.len()).max().unwrap_or(0) as f32 * fs * 0.61;
                ui.set_min_size(vec2(
                    (text_w + gutter + marker + 20.).max(r.width() - 2.),
                    line_h * rows.len() as f32 + 2. * top - 2.,
                ));
                let p = ui.min_rect().min;
                let w = ui.min_rect().width();
                for (i, line) in rows.iter().enumerate() {
                    let y = p.y + top + i as f32 * line_h;
                    let num = rect(p.x, y, gutter - 11. * k, line_h);
                    right(ui, num, &line.number.to_string(), fs * 0.92, WHITE);
                    if line.sign != ' ' {
                        let added = line.sign == '+';
                        let (bg, c) = if added {
                            (Color32::from_rgb(0, 44, 6), GREEN)
                        } else {
                            (Color32::from_rgb(43, 20, 53), PINK)
                        };
                        let row = rect(p.x + gutter, y, w - gutter, line_h + 0.25);
                        fill(ui, row, bg);
                        fill(ui, rect(row.left(), y, 2., line_h), c);
                        mid(
                            ui,
                            rect(row.left(), y, marker * 0.73, line_h),
                            &line.sign.to_string(),
                            fs,
                            c,
                        );
                    }
                    let sr = ui.interact(
                        rect(p.x + gutter, y, w - gutter, line_h),
                        ui.id().with(("code", i)),
                        Sense::hover(),
                    );
                    sr.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Label,
                            true,
                            format!(
                                "{} {}",
                                match line.sign {
                                    '+' => "Added",
                                    '-' => "Removed",
                                    _ => "",
                                },
                                line.code
                            ),
                        )
                    });
                    syntax(
                        ui,
                        rect(p.x + gutter + marker, y, w - gutter - marker, line_h),
                        &line.code,
                        fs,
                    );
                }
                divider(ui, p.x + gutter, p.y, p.y + ui.min_rect().height());
            });
        frame(ui, r, LINE);
    }

    fn prompt(&mut self, ui: &mut Ui, r: Rect, k: f32) {
        frame(ui, r, WHITE);
        let split = r.right() - 132. * k;
        divider(ui, split, r.top() + 9. * k, r.bottom() - 9. * k);
        let text_r = rect(
            r.left() + 13. * k,
            r.top() + 3.,
            r.width() - 150. * k,
            r.height() - 6.,
        );
        let res = ui.place(
            text_r,
            TextEdit::singleline(&mut self.command)
                .id_salt("action")
                .hint_text("Local action…   /help")
                .char_limit(80)
                .font(mono(16.5 * k))
                .frame(false)
                .desired_width(text_r.width()),
        );
        if self.focus_command {
            res.request_focus();
            self.focus_command = false
        }
        let send = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if res.has_focus() {
            frame(ui, r.shrink(2.), WHITE)
        }
        let menu = rect(split + 3., r.top() + 2., 61. * k, r.height() - 4.);
        let help = tap(ui, menu, "commands", "Local actions (F1)", true);
        icon(ui.painter(), menu.center(), 23. * k, Icon::Menu, WHITE);
        if help.clicked() {
            self.dialog = Some(Dialog::Menu)
        }
        let b = rect(
            r.right() - 58. * k,
            r.top() + 7. * k,
            50. * k,
            r.height() - 14. * k,
        );
        fill(ui, b, WHITE);
        icon(ui.painter(), b.center(), 21. * k, Icon::Send, BLACK);
        let action = tap(ui, b, "send", "Submit local action", true);
        if action.clicked() || send {
            self.command(ui.ctx())
        }
    }

    fn agents(&mut self, ui: &Ui, r: Rect, k: f32) {
        let x = r.left() + 20. * k;
        let width = r.width() - 34. * k;
        let h = (r.height() * 0.051).max(34.);
        let title = rect(x + 6. * k, r.top() + 5. * k, width - 10. * k, h - 5. * k);
        let preview = self.signal.graph.preview;
        if let Some(current) = preview {
            bold(
                ui,
                rect(
                    title.left(),
                    title.top(),
                    title.width() - 186. * k,
                    title.height(),
                ),
                "GRAPH DEMO",
                19. * k,
            );
            for (idx, (text, choice)) in [
                ("0", Some(0)),
                ("1", Some(1)),
                ("5", Some(5)),
                ("EXIT", None),
            ]
            .iter()
            .enumerate()
            {
                let switch = rect(
                    title.right() - (177. - idx as f32 * 39.) * k,
                    title.center().y - 13. * k,
                    if idx == 3 { 60. * k } else { 32. * k },
                    26. * k,
                );
                let control = if let Some(n) = choice {
                    format!("Preview {n} synthetic children")
                } else {
                    "Close synthetic preview".into()
                };
                let selected = *choice == Some(current);
                if selected {
                    fill(ui, switch, WHITE)
                }
                frame(ui, switch, LINE);
                let response = tap(ui, switch, ("demo", idx), &control, true);
                mid(
                    ui,
                    switch,
                    text,
                    14. * k,
                    if selected { BLACK } else { WHITE },
                );
                if response.clicked() {
                    self.signal
                        .graph
                        .demo(*choice, std::time::Instant::now(), self.reduced);
                    ui.ctx().request_repaint();
                }
            }
        } else {
            let demo = rect(
                title.right() - 165. * k,
                title.center().y - 13. * k,
                65. * k,
                26. * k,
            );
            if tap(
                ui,
                demo,
                "graph-demo",
                "Open synthetic subagent preview",
                self.idle(),
            )
            .on_hover_text("Preview synthetic children. Live results stay unchanged.")
            .clicked()
            {
                self.signal
                    .graph
                    .demo(Some(0), std::time::Instant::now(), self.reduced);
                ui.ctx().request_repaint();
            }
            mid(
                ui,
                demo,
                "DEMO",
                13. * k,
                if self.idle() { SUB } else { DIM },
            );
            let switch = rect(
                title.right() - 100. * k,
                title.center().y - 13. * k,
                97. * k,
                26. * k,
            );
            bold(
                ui,
                rect(
                    title.left(),
                    title.top(),
                    title.width() - 100. * k,
                    title.height(),
                ),
                "AGENT CONTROL",
                21. * k,
            );
            let tab = tap(
                ui,
                switch,
                "route-view",
                "Switch between offline stages and provider presets",
                true,
            );
            right(
                ui,
                switch.shrink2(vec2(19. * k, 0.)),
                if self.route_mode { "STAGES" } else { "ROUTES" },
                13. * k,
                SUB,
            );
            if self.route_mode {
                rule(
                    ui,
                    switch.right() - 16. * k,
                    switch.right(),
                    switch.center().y,
                )
            } else {
                cross(
                    ui.painter(),
                    pos2(switch.right() - 8. * k, switch.center().y),
                    7. * k,
                )
            }
            if tab.clicked() {
                self.route_mode = !self.route_mode
            }
        }
        rule(ui, x, x + width, title.bottom());
        let graph_h = (r.height() * 0.325).max(138.);
        let graph = rect(
            x + 13. * k,
            title.bottom() + 19. * k,
            width - 30. * k,
            graph_h - 41. * k,
        );
        let mode = if self.data.stopped() {
            "STOPPED"
        } else if self.waiting() {
            "PAUSED"
        } else if self.paused() {
            "PAUSE QUEUED"
        } else if self.signal.active.is_some() {
            "RUNNING"
        } else if self.route_mode {
            "PRESETS"
        } else {
            "OFFLINE"
        };
        let version = if self.data.loaded() {
            format!("v{}", self.data.version)
        } else {
            "FIXTURE".to_string()
        };
        if let Some(i) = self
            .signal
            .draw(ui, graph, self.reduced, self.paused(), &version, mode)
        {
            self.inspect_stage(i);
        }
        let cards_y = title.bottom() + graph_h;
        let card_h = (r.bottom() - cards_y) / 3.;
        for i in 0..3 {
            let card = rect(x, cards_y + i as f32 * card_h, width, card_h);
            self.stage(ui, card, k, i);
        }
    }

    fn inspect_stage(&mut self, i: usize) {
        if self.route_mode {
            self.role(i);
            return;
        }
        match i {
            0 => {
                self.receipt = 0;
                self.visit(Page::Receipts)
            }
            1 => self.visit(Page::Knowledge),
            _ => self.visit(Page::Evaluations),
        }
    }

    fn stage(&mut self, ui: &Ui, r: Rect, k: f32, i: usize) {
        let (x, y, w, h) = (r.left(), r.top(), r.width(), r.height());
        let running = self.signal.active.map(|p| p as usize) == Some(i);
        let head = rect(x, y, w, h * 0.255);
        rule(ui, x, x + w, y);
        rule(ui, x, x + w, head.bottom());
        let title = if self.route_mode {
            ["BUILD", "CRITIC", "REVIEWER"][i]
        } else {
            ["BUILD", "CRITIQUE", "VERIFY"][i]
        };
        let open = tap(ui, head, ("stage", i), &format!("Inspect {title}"), true);
        if running {
            fill(ui, head, Color32::from_gray(29))
        }
        bold(
            ui,
            rect(x + 6. * k, y, w - 50. * k, head.height()),
            &format!("0{}  {title}", i + 1),
            (22. * k).min(head.height() * 0.64),
        );
        icon(
            ui.painter(),
            pos2(r.right() - 18. * k, head.center().y),
            (25. * k).min(head.height() * 0.70),
            Icon::Triad,
            WHITE,
        );
        if open.clicked() {
            self.inspect_stage(i)
        }
        let route = &self.data.routes[ROLES[i]];
        let backend = self.data.run["config"]["model"]
            .as_str()
            .unwrap_or("repair");
        let rule_id = self.data.proposal["candidate"]["tactic"]
            .as_str()
            .unwrap_or("Pending");
        let (l1, v1, l2, v2) = if self.route_mode {
            (
                "Provider",
                route["provider"].as_str().unwrap_or("Unknown"),
                "Model",
                route["model"].as_str().unwrap_or("Unknown"),
            )
        } else {
            [
                (
                    "Engine",
                    if self.cli.is_native() {
                        "Rust"
                    } else {
                        "Kryzz"
                    },
                    "Method",
                    backend,
                ),
                ("Reviewer", "Rules", "Tactic", rule_id),
                (
                    "Verifier",
                    if self.cli.is_native() {
                        "Rust"
                    } else {
                        "Kryzz"
                    },
                    "Gate",
                    "Paired",
                ),
            ][i]
        };
        let values = [(l1, v1.to_string()), (l2, v2.to_string())];
        let line = x + w * 0.572;
        let first = x + w * 0.166;
        let b_y = y + h * 0.454;
        let b_h = h * 0.178;
        let settings = rect(x, y + h * 0.31, w * 0.13, h * 0.32);
        let edit = tap(
            ui,
            settings,
            ("sliders", i),
            "Configure app role preset",
            true,
        );
        icon(
            ui.painter(),
            pos2(x + 22. * k, y + h * 0.47),
            25. * k,
            Icon::Sliders,
            WHITE,
        );
        if edit.clicked() {
            self.role(i)
        }
        for (j, (name, value)) in values.iter().enumerate() {
            let a = if j == 0 { first } else { line + w * 0.05 };
            let b = if j == 0 {
                line - w * 0.048
            } else {
                x + w - 6. * k
            };
            let box_r = rect(a, b_y, b - a, b_h);
            let caption = rect(a, y + 0.304 * h, b - a, h * 0.135);
            left(
                ui,
                caption,
                name,
                (14. * k).max(11.5).min(caption.height() * 0.83),
                WHITE,
            );
            frame(ui, box_r, LINE);
            let res = tap(
                ui,
                box_r,
                ("inspect", i, j),
                &format!("{name} {value}, inspect"),
                true,
            );
            left(
                ui,
                rect(a + 11. * k, b_y, b - a - 34. * k, b_h),
                value,
                (15.6 * k).min(b_h * 0.67),
                WHITE,
            );
            arrow(
                ui.painter(),
                pos2(b - 13. * k, box_r.center().y),
                true,
                4.8 * k,
                WHITE,
            );
            if res.clicked() {
                self.inspect_stage(i)
            }
            res.on_hover_text(if self.route_mode {
                format!("Edit {name} · {value}")
            } else {
                format!("Inspect {name} · {value}")
            });
        }
        divider(ui, line, y + 0.335 * h, y + 0.625 * h);
        let bottom = rect(x + 9. * k, y + h * 0.706, w - 13. * k, h * 0.183);
        divider(ui, line, bottom.top(), bottom.bottom());
        if self.route_mode {
            let (mode, billing) = self.data.catalog.billing(&values[0].1, &values[1].1);
            left(
                ui,
                rect(
                    bottom.left(),
                    bottom.top(),
                    line - bottom.left() - 10.,
                    bottom.height(),
                ),
                &mode,
                14.6 * k,
                SUB,
            );
            left(
                ui,
                rect(
                    line + 14. * k,
                    bottom.top(),
                    r.right() - line - 16. * k,
                    bottom.height(),
                ),
                &billing,
                14.6 * k,
                SUB,
            );
            return;
        }
        let bits = match i {
            0 => self.data.checks(),
            1 if self.data.proposal.is_object() => vec![true],
            1 => vec![],
            _ => self.data.pairs(),
        };
        let good = bits.iter().filter(|v| **v).count();
        let done = !bits.is_empty() && good == bits.len();
        let count = if bits.is_empty() {
            "--".into()
        } else if i == 1 {
            "1 rule".into()
        } else {
            format!("{good}/{}", bits.len())
        };
        let meter = rect(
            bottom.left(),
            bottom.center().y - 5.6 * k,
            (line - bottom.left()) * 0.65,
            11.2 * k,
        );
        if !self.show_counts || bits.is_empty() {
            frame(ui, meter, DIM);
        } else {
            let seg = meter.width() / bits.len() as f32;
            for (j, ok) in bits.iter().enumerate() {
                let b = rect(
                    meter.left() + seg * j as f32,
                    meter.top(),
                    seg - 1.5,
                    meter.height(),
                );
                if *ok {
                    fill(ui, b, WHITE)
                } else {
                    frame(ui, b, WHITE)
                }
            }
        }
        right(
            ui,
            rect(
                meter.right() + 2.,
                bottom.top(),
                line - meter.right() - 12. * k,
                bottom.height(),
            ),
            &count,
            14.5 * k,
            WHITE,
        );
        let status = if self.data.stopped() {
            "Stopped"
        } else if matches!(self.signal.stages[i].state, crate::graph::State::Failed(_)) {
            self.signal.stages[i].state.label()
        } else if self.signal.stages[i].state == crate::graph::State::Complete && bits.is_empty() {
            "Complete"
        } else if self.waiting() && running {
            "Paused"
        } else if running {
            "Running"
        } else {
            match i {
                0 if self.data.run["passed"] == true => "Passed",
                0 if self.data.run["passed"] == false => "Failed",
                1 if self.data.state() == "approved" && !self.data.active() => "Rolled back",
                1 if self.data.active() => "Approved",
                1 if self.data.state() == "rejected" => "Rejected",
                1 if self.data.proposal.is_object() => "Proposed",
                2 if self.data.state() == "eligible" => "Eligible",
                2 if self.data.state() == "approved" => "Passed",
                2 if self.data.state() == "rejected" => "Closed",
                2 if self.data.state() == "evaluating" => "Incomplete",
                _ => "Waiting",
            }
        };
        let c = pos2(line + 26. * k, bottom.center().y);
        if done
            && !matches!(self.signal.stages[i].state, crate::graph::State::Failed(_))
            && !running
            && !matches!(
                status,
                "Proposed" | "Rejected" | "Closed" | "Stopped" | "Rolled back"
            )
        {
            icon(ui.painter(), c, 21. * k, Icon::Checks, WHITE)
        } else {
            ui.painter().circle_stroke(c, 8.5 * k, (1., WHITE));
        }
        left(
            ui,
            rect(
                line + 46. * k,
                bottom.top(),
                r.right() - line - 48. * k,
                bottom.height(),
            ),
            status,
            14.6 * k,
            WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn responsive_navigation_and_workspace() {
        for w in [
            700., 820., 900., 980., 1169., 1170., 1320., 1584., 1920., 2560.,
        ] {
            let l = LayoutSpec::new(rect(0., 0., w, 720.));
            assert!(l.main.width() > 530.);
            assert_eq!(l.main.left(), l.side.right());
            assert_eq!(l.main.top(), l.bar.bottom());
            if let Some(rail) = l.agent {
                assert!(rail.width() >= 302.);
                assert_eq!(rail.left(), l.main.right())
            }
        }
    }
}
