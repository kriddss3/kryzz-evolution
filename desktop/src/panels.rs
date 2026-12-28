use crate::{
    app::{Dialog, Page, Workbench},
    bridge::Action,
    catalog::{Route, ROLES},
    diff,
    paint::*,
};
use eframe::egui::*;
use serde_json::Value;

fn small(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(SUB).size(14.5));
}
fn section(ui: &mut Ui, text: &str) {
    ui.add_space(5.);
    ui.separator();
    ui.label(RichText::new(text).monospace().size(16.5).strong());
}
fn row(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(142., 19.), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(142.);
            ui.label(RichText::new(key).color(SUB).monospace());
        });
        ui.add(Label::new(RichText::new(value).monospace()).wrap());
    });
}
fn pretty(v: &Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| {
        if v.is_null() {
            "Unknown".into()
        } else {
            v.to_string()
        }
    })
}
fn splits(ui: &mut Ui, s: &Value) {
    Grid::new("summaries")
        .min_row_height(22.)
        .spacing([18., 10.])
        .striped(true)
        .show(ui, |ui| {
            for heading in ["Split", "Before", "After", "Lost", "Protected*"] {
                ui.monospace(heading);
            }
            ui.end_row();
            for name in ["train", "validation", "holdout"] {
                ui.monospace(name);
                let v = &s["evidence"][name]["summary"];
                if v.is_object() {
                    for field in ["old_pass", "new_pass"] {
                        ui.monospace(format!("{}/{}", pretty(&v[field]), pretty(&v["tasks"])));
                    }
                    for field in ["lost_checks", "protected_failures"] {
                        ui.monospace(
                            v[field]
                                .as_array()
                                .map(|m| m.len().to_string())
                                .unwrap_or_else(|| "?".into()),
                        );
                    }
                } else {
                    for _ in 0..4 {
                        ui.monospace("—");
                    }
                }
                ui.end_row();
            }
        });
    small(
        ui,
        "* Protected failures. A dash means no completed comparison.",
    );
}

impl Workbench {
    pub fn details(&mut self, ui: &mut Ui, body: Rect, k: f32) {
        let pad = (body.width() * 0.049).min(45.);
        let r = body.shrink2(vec2(pad, 14. * k));
        let back = rect(r.left(), r.top(), 37. * k, 39. * k);
        let b = tap(ui, back, "back", "Back to session (Esc)", true);
        icon(ui.painter(), back.center(), 22. * k, Icon::Back, WHITE);
        if b.clicked() {
            self.visit(Page::Sessions);
            return;
        }
        bold(
            ui,
            rect(
                back.right() + 12. * k,
                r.top(),
                r.width() - 190. * k,
                39. * k,
            ),
            &self.page.title().to_ascii_uppercase(),
            22. * k,
        );
        if button(
            ui,
            rect(r.right() - 110. * k, r.top(), 110. * k, 34. * k),
            "refresh",
            "Refresh",
            self.idle(),
            false,
        ) {
            self.launch(Action::Load, ui.ctx());
        }
        rule(ui, r.left(), r.right(), back.bottom() + 5.);
        let content = rect(
            r.left(),
            back.bottom() + 20.,
            r.width(),
            r.bottom() - back.bottom() - 20.,
        );
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(content)
                .id_salt(("details", self.page as usize)),
        );
        child.set_clip_rect(content);
        ScrollArea::vertical().auto_shrink([false,false]).show(&mut child,|ui|{
            ui.set_max_width(content.width()-14.);
            ui.spacing_mut().item_spacing.y=9.;
            ui.style_mut().wrap_mode = None;
            if !self.data.loaded() && !matches!(self.page,Page::Projects|Page::Settings){
                ui.label("Load the project to read its local CLI records.");
                if ui.add_enabled(self.idle(),Button::new("Load project")).clicked(){self.launch(Action::Load,ui.ctx())}
                small(ui,"Opening a new project creates private, local state. No model is contacted.");
                if self.page!=Page::Evaluations{return}
            }
            match self.page {
                Page::Projects=>self.projects_panel(ui),
                Page::Knowledge=>self.knowledge_panel(ui),
                Page::Providers=>self.provider_panel(ui),
                Page::Evaluations=>self.evaluations_panel(ui),
                Page::Settings=>self.settings_panel(ui),
                Page::Audit=>self.audit_panel(ui),
                Page::Receipts=>self.receipts_panel(ui),
                Page::Sessions|Page::Agents|Page::Skills=>{}
            }
        });
    }

    fn projects_panel(&mut self, ui: &mut Ui) {
        ui.heading("Offline projects");
        ui.label("Each project keeps its own retry fixture, decisions and role settings. Start a new project to repeat the paired comparison.");
        section(ui, "OPEN OR CREATE");
        small(
            ui,
            "Choose a short lowercase ID. Keep private information out of the ID.",
        );
        ui.horizontal(|ui| {
            let editor = ui.add(
                TextEdit::singleline(&mut self.project_input)
                    .char_limit(48)
                    .font(mono(16.))
                    .hint_text("e.g. retry-lab-2")
                    .desired_width((ui.available_width() - 105.).max(100.)),
            );
            if ui.add_enabled(self.idle(), Button::new("Open")).clicked()
                || (editor.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                self.select(self.project_input.trim().to_string(), ui.ctx());
            }
        });
        section(ui, "SAVED LOCALLY");
        if self.projects.is_empty() {
            small(
                ui,
                "No saved projects yet. Run the fixture or open a project ID above.",
            )
        }
        for name in self.projects.clone() {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(self.idle(), Button::new(&name)).clicked() {
                    self.select(name.clone(), ui.ctx())
                }
                if name == self.cli.project {
                    ui.monospace("Selected");
                }
            });
        }
        section(ui, "SCOPE");
        small(ui,"The desktop works with its own project directory. It cannot apply edits to your source tree. Use the Kryzz CLI for other tasks.");
    }

    fn knowledge_panel(&mut self, ui: &mut Ui) {
        ui.heading("Project lessons");
        let active = &self.data.skills["active"]["retry-bounds"];
        if active.is_object() {
            row(
                ui,
                "Active rule",
                &format!("retry-bounds@{}", pretty(&active["version"])),
            );
            ui.label(pretty(&active["body"]));
            row(ui, "Proposal", &pretty(&active["promotion"]));
        } else {
            ui.label("No active lesson in this project.");
        }
        let p = &self.data.proposal;
        if p.is_object() {
            section(ui, "REVIEW HISTORY");
            row(ui, "Proposal", &pretty(&p["id"]));
            row(ui, "Decision", self.data.state());
            row(
                ui,
                "Origin run",
                &pretty(&p["candidate"]["provenance"]["run"]),
            );
            row(ui, "Tactic", &pretty(&p["candidate"]["tactic"]));
            row(
                ui,
                "Signals",
                &pretty(&p["candidate"]["provenance"]["signals"]),
            );
            ui.monospace(pretty(&p["diff"]));
            self.decision_controls(ui);
        } else {
            small(ui,"A failed fixture check can lead to a proposed rule. Approval always requires your decision.")
        }
        section(ui, "REUSE");
        row(ui, "Latest run", &pretty(&self.data.run["used"]));
        small(ui,"An approved rule influences the next repair for matching tags. Rolling it back disables future reuse and leaves earlier receipts intact.");
    }

    fn decision_controls(&mut self, ui: &mut Ui) {
        let enabled = self.idle() && !self.data.stopped();
        let state = self.data.state().to_string();
        let pid = pretty(&self.data.proposal["id"]);
        ui.horizontal_wrapped(|ui| {
            if state == "proposed"
                && ui
                    .add_enabled(enabled, Button::new("Verify proposal"))
                    .clicked()
            {
                self.launch(Action::Verify(pid), ui.ctx())
            }
            if matches!(state.as_str(), "proposed" | "evaluating" | "eligible")
                && ui
                    .add_enabled(
                        enabled,
                        Button::new(if state == "eligible" {
                            "Review decision"
                        } else {
                            "Review rejection"
                        }),
                    )
                    .clicked()
            {
                self.dialog = Some(Dialog::Decision)
            }
            if self.data.active()
                && ui
                    .add_enabled(enabled, Button::new("Roll back lesson"))
                    .clicked()
            {
                self.dialog = Some(Dialog::Rollback)
            }
            if ui.button("View receipt").clicked() {
                self.visit(Page::Receipts);
                self.receipt = 1
            }
        });
        if state == "evaluating" && self.idle() {
            small(ui,"This comparison was interrupted. Reject the incomplete proposal and open a fresh project. A consumed holdout cannot be reopened.")
        }
    }

    fn evaluations_panel(&mut self, ui: &mut Ui) {
        ui.heading("Paired verification");
        if self.data.proposal.is_object() {
            row(ui, "Gate decision", self.data.state());
            if let Some(reason) = self.data.proposal["reason"].as_str() {
                row(ui, "Reason", reason)
            }
            row(
                ui,
                "Holdout",
                &pretty(&self.data.status["suites"]["retry-v1"]["holdout"]),
            );
            splits(ui, &self.data.proposal);
            self.decision_controls(ui);
        } else {
            ui.label("The checker compares the baseline with the proposed lesson on identical tasks. Only a qualifying improvement can be approved.");
        }
        section(ui, "TRAINING CHECKS   /   retry_policy.py");
        let checks = self.data.checks();
        if checks.is_empty() {
            small(
                ui,
                "The fixture shows the inputs and expected results. No run has been measured.",
            )
        } else {
            row(ui, "Latest run", &pretty(&self.data.run["id"]));
            row(
                ui,
                "Time",
                &format!("{} ms", pretty(&self.data.run["metrics"]["check_ms"])),
            );
        }
        Grid::new("checks")
            .min_row_height(22.)
            .striped(true)
            .spacing([23., 9.])
            .show(ui, |ui| {
                for name in ["Case", "Status", "Ceiling", "Expected", "Result"] {
                    ui.monospace(name);
                }
                ui.end_row();
                for (i, test) in diff::TASK["checks"].as_array().unwrap().iter().enumerate() {
                    ui.monospace(format!("{:02}", i + 1));
                    ui.monospace(pretty(&test["args"][0]));
                    ui.monospace(pretty(&test["args"][1]));
                    ui.monospace(pretty(&test["expect"]));
                    ui.monospace(match checks.get(i) {
                        Some(true) => "PASS",
                        Some(false) => "FAIL",
                        None => "—",
                    });
                    ui.end_row();
                }
            });
        small(ui,"The CLI’s bounded interpreter evaluates these cases. No provider can vote to override a failed check.");
    }

    fn provider_panel(&mut self, ui: &mut Ui) {
        ui.heading("App route presets");
        if self.cli.is_native() {
            small(ui,"Rust preview · local presets only. OpenCode, model requests and Parallel search cannot run in this build.");
            if let Some(n) = self.data.plan["invocations"].as_array().map(Vec::len) {
                row(ui, "Planned roles", &format!("{n} automatic · 0 executed"));
                row(
                    ui,
                    "Spend required",
                    &pretty(&self.data.plan["requires_spend"]),
                );
            }
        }
        ui.label("Saving a preset only updates this project's CLI settings. Offline repair and the deterministic checker stay fixed for this fixture.");
        small(ui, &self.data.catalog.source);
        section(ui, "SELECT ROLE");
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ROLES.iter().enumerate() {
                if ui
                    .selectable_label(
                        self.route.role == i,
                        RichText::new(name.to_uppercase()).monospace(),
                    )
                    .clicked()
                {
                    self.role(i)
                }
            }
        });
        let role = ROLES[self.route.role];
        small(
            ui,
            [
                "The builder proposes a patch.",
                "The critic examines measured signals.",
                "The reviewer may propose a lesson. The verifier remains fixed.",
            ][self.route.role],
        );
        let saved = &self.data.routes[role];
        row(
            ui,
            "Saved",
            &format!(
                "{}  /  {}",
                pretty(&saved["provider"]),
                pretty(&saved["model"])
            ),
        );
        section(ui, "PROVIDER AND MODEL");
        let old = self.route.provider.clone();
        let available = &self.data.catalog.providers;
        ComboBox::from_id_salt("provider")
            .width(215.)
            .selected_text(&self.route.provider)
            .show_ui(ui, |ui| {
                for p in available
                    .iter()
                    .filter(|p| p.roles.iter().any(|r| r == role))
                {
                    ui.selectable_value(
                        &mut self.route.provider,
                        p.id.clone(),
                        format!("{}  /  {}", p.id, p.title),
                    );
                }
            });
        if old != self.route.provider {
            self.route.model = match self.route.provider.as_str() {
                "manual" => "operator",
                "rules" => "signal-v1",
                _ => "",
            }
            .into();
            self.route.port = 11434;
        }
        if let Some(p) = available.iter().find(|p| p.id == self.route.provider) {
            if !p.models.is_empty() {
                ComboBox::from_id_salt("models")
                    .width(250.)
                    .selected_text("Catalog models")
                    .show_ui(ui, |ui| {
                        for id in &p.models {
                            ui.selectable_value(&mut self.route.model, id.clone(), id);
                        }
                    });
            }
        }
        if self.route.provider == "opencode" {
            let prefix = self
                .route
                .model
                .split_once('/')
                .map(|(id, _)| id)
                .unwrap_or("")
                .to_string();
            ComboBox::from_id_salt("opencode-service")
                .width(235.)
                .selected_text(if prefix.is_empty() {
                    "Select a service"
                } else {
                    &prefix
                })
                .show_ui(ui, |ui| {
                    for p in available.iter().filter(|p| {
                        p.roles.iter().any(|r| r == role) && p.via.iter().any(|v| v == "opencode")
                    }) {
                        if ui
                            .selectable_label(p.id == prefix, format!("{}  /  {}", p.id, p.title))
                            .clicked()
                            && p.id != prefix
                        {
                            self.route.model = format!("{}/", p.id);
                        }
                    }
                });
            small(ui,"The service prefix selects the billing route. Enter an exact model ID after the slash.");
        }
        let hint = match self.route.provider.as_str() {
            "opencode" if self.data.catalog.model_limit() > 79 => {
                "SERVICE/MODEL, e.g. deepseek/MODEL"
            }
            "opencode" => "local/model or orcarouter/vendor/model",
            "rules" => "Fixed rules",
            "manual" => "Operator label",
            _ => "Exact model ID",
        };
        ui.add_enabled(
            self.route.provider != "rules",
            TextEdit::singleline(&mut self.route.model)
                .hint_text(hint)
                .char_limit(self.data.catalog.model_limit())
                .desired_width(ui.available_width() - 10.)
                .font(mono(15.)),
        );
        small(
            ui,
            "Model IDs only. Do not paste tokens, keys or account details.",
        );
        let (mode, billing) = self
            .data
            .catalog
            .billing(&self.route.provider, &self.route.model);
        let description = match mode.as_str() {
            "Manual" | "Interactive" | "Offline" | "Unknown" => mode,
            _ => format!("{mode}  /  automatic after CLI authorization"),
        };
        row(ui, "Invocation", &description);
        row(ui, "Billing route", &billing);
        if self.route.local() {
            ui.horizontal(|ui| {
                ui.label("Loopback port");
                ui.add(DragValue::new(&mut self.route.port).range(1024..=65535));
            });
        }
        if !matches!(self.route.provider.as_str(), "manual" | "rules" | "alibaba") {
            section(ui, "PER-ROLE LIMITS");
            Grid::new("limits").spacing([24., 9.]).show(ui, |ui| {
                ui.monospace("Seconds");
                ui.add(DragValue::new(&mut self.route.seconds).range(1..=90));
                ui.end_row();
                ui.monospace("Total tokens");
                ui.add(
                    DragValue::new(&mut self.route.tokens)
                        .range(1..=100000)
                        .speed(25),
                );
                ui.end_row();
                ui.monospace("Output tokens");
                ui.add(
                    DragValue::new(&mut self.route.output)
                        .range(1..=8192)
                        .speed(8),
                );
                ui.end_row();
            });
            small(ui,"The CLI applies these limits in a separately authorized app cycle. They do not guarantee a price.");
        } else {
            small(ui,"Manual and interactive routes require an operator. Offline rules use no model. No automatic request is enabled here.");
        }
        let valid = self.route.args(&self.data.catalog);
        if let Err(msg) = &valid {
            small(ui, msg)
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.idle() && !self.data.stopped() && valid.is_ok(),
                    Button::new("Save preset"),
                )
                .clicked()
            {
                self.launch(Action::Save(self.route.clone()), ui.ctx())
            }
            if ui.button("Reset fields").clicked() {
                self.route = Route::from(&self.data.routes, self.route.role)
            }
        });
        section(ui, "PROVIDER DIRECTORY");
        for p in &self.data.catalog.providers {
            let (m, b) = self.data.catalog.billing(
                &p.id,
                if p.id == self.route.provider {
                    &self.route.model
                } else {
                    ""
                },
            );
            row(ui, &p.id, &format!("{m}  /  {b}"));
        }
    }

    fn settings_panel(&mut self, ui: &mut Ui) {
        use crate::runtime::Core;
        ui.heading("Project runtime");
        let current = self.cli.core();
        let mut next = current;
        let available = self.idle() && !self.library.working();
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(
                available && (self.cores.paired() || current == Core::Rust),
                |ui| {
                    ui.selectable_value(&mut next, Core::Rust, Core::Rust.label());
                },
            );
            ui.add_enabled_ui(available && !self.cores.packaged, |ui| {
                ui.selectable_value(&mut next, Core::Legacy, Core::Legacy.label());
            });
        });
        if current != next {
            self.switch_core(next)
        }
        small(ui,"Changing the core clears this view and keeps each project in its own directory. Load the selected project to verify the pairing.");
        if self.cli.is_native() {
            if let Ok(binding) = self.cli.binding() {
                row(ui, "CLI file", &binding.path.display().to_string());
                row(ui, "Expected SHA-256", &binding.sha256);
            }
            if self.data.loaded() {
                row(ui, "Verified core", &self.data.version);
                row(
                    ui,
                    "Capabilities",
                    "Offline runs, paired checks, approval, rollback, routes and learned records",
                );
                row(ui, "Engine events", "No live transport in this preview");
            } else {
                small(
                    ui,
                    "The CLI digest and capabilities are checked when loading a project.",
                )
            }
            small(ui,"The Rust preview launches the paired Rust CLI directly. External models, Docker tasks and search are unavailable here.");
        }
        if !self.cores.paired() {
            small(ui, crate::runtime::MISSING)
        }
        section(ui, "DISPLAY");
        ui.checkbox(&mut self.reduced, "Reduce motion");
        small(
            ui,
            "Keep static status markers. Skip movement, flashes, pulses and hover fades.",
        );
        ui.checkbox(&mut self.show_counts, "Draw segmented check indicators");
        ui.horizontal_wrapped(|ui| {
            for (name, size) in [("Wide", [1320., 826.]), ("Compact", [980., 700.])] {
                if ui.button(name).clicked() {
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::InnerSize(size.into()));
                }
            }
            if ui.button("Reset zoom").clicked() {
                ui.ctx().set_zoom_factor(1.)
            }
        });
        small(ui,"Use Ctrl + or Ctrl − for zoom. Display options apply to this window. Start with --reduced-motion to skip animation from launch.");
        section(ui, "LOCAL RUNTIME");
        row(ui, "Desktop", env!("CARGO_PKG_VERSION"));
        row(
            ui,
            "CLI",
            if self.data.loaded() {
                &self.data.version
            } else {
                "Not loaded"
            },
        );
        row(ui, "State", &self.cli.home.display().to_string());
        if !self.cli.is_native() {
            row(
                ui,
                "Source",
                &self
                    .cli
                    .root
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Installed package".into()),
            );
        }
        small(ui,"This build runs only the bundled retry task. It sends no prompts, reads no provider credentials and launches no live models.");
        if ui
            .add_enabled(self.idle(), Button::new("Check CLI and load project"))
            .clicked()
        {
            self.launch(Action::Load, ui.ctx())
        }
        section(ui, "KEYBOARD");
        for (a, b) in [
            ("Ctrl K", "Local action field"),
            ("F1", "Action menu"),
            ("Ctrl R", "Reload project"),
            ("Esc", "Dismiss or return to session"),
            ("Tab / Shift Tab", "Move focus"),
            ("Enter / Space", "Activate a focused control"),
        ] {
            row(ui, a, b)
        }
    }

    fn audit_panel(&mut self, ui: &mut Ui) {
        ui.heading("Recent CLI events");
        small(
            ui,
            "The last ten events come from the local project ledger.",
        );
        let events = self.data.status["recent"].as_array();
        if events.is_none_or(Vec::is_empty) {
            ui.label("No events recorded yet.");
            return;
        }
        for e in events.unwrap().iter().rev() {
            ui.separator();
            ui.monospace(format!(
                "{}   /   {}",
                pretty(&e["event"]),
                pretty(&e["ref"])
            ));
            small(ui, pretty(&e["at"]));
        }
    }

    fn receipts_panel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Run", "Proposal", "Routes", "Skills", "Engine plan"]
                .iter()
                .enumerate()
            {
                if i == 4 && !self.cli.is_native() {
                    continue;
                }
                ui.selectable_value(&mut self.receipt, i, *name);
            }
        });
        let record = [
            &self.data.run,
            &self.data.proposal,
            &self.data.routes,
            &self.data.skills,
            &self.data.plan,
        ][self.receipt];
        if record.is_null() {
            ui.label("No receipt available yet.");
            return;
        }
        small(ui, "Read-only CLI JSON. Keep project records private.");
        ui.separator();
        let serialized = serde_json::to_string_pretty(record).unwrap_or_default();
        ui.add(
            Label::new(RichText::new(serialized).monospace().size(13.8))
                .selectable(true)
                .wrap(),
        );
    }

    pub fn modal(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog else { return };
        let modal = Modal::new(Id::new("confirmation"))
            .backdrop_color(Color32::from_black_alpha(196))
            .frame(
                Frame::new()
                    .fill(BLACK)
                    .stroke((1., WHITE))
                    .inner_margin(22),
            );
        let response=modal.show(ctx,|ui|{
            ui.set_width((ctx.screen_rect().width()-90.).clamp(330.,550.));
            match dialog{
                Dialog::Decision=>{
                    let id=pretty(&self.data.proposal["id"]);
                    ui.heading("Review lesson");
                    row(ui,"Project",&self.cli.project);
                    row(ui,"Proposal",&id);
                    row(ui,"Core",self.cli.core().label());
                    ui.monospace(pretty(&self.data.proposal["candidate"]["body"]));
                    splits(ui,&self.data.proposal);
                    let eligible=self.data.state()=="eligible";
                    if eligible {ui.label("Approval activates retry-bounds in this project and reruns the local fixture. The source file remains untouched.")}
                    else{ui.label("This proposal is incomplete. Rejecting it closes the proposal. A consumed holdout stays closed.")};
                    ui.separator();
                    ui.horizontal_wrapped(|ui|{
                        if ui.button("Cancel").clicked(){self.dialog=None}
                        let ok=self.idle() && !self.data.stopped();
                        if ui.add_enabled(ok,Button::new("Reject")).clicked(){self.launch(Action::Reject(id.clone(), self.data.reviewed()),ctx)}
                        if eligible && ui.add_enabled(ok,Button::new("Approve & replay")).clicked(){self.visit(Page::Sessions);self.launch(Action::Approve(id,self.data.reviewed()),ctx)}
                    });
                }
                Dialog::Rollback|Dialog::Resume=>{
                    let rollback=dialog==Dialog::Rollback;
                    ui.heading(if rollback{"Roll back lesson"}else{"Resume project"});
                    row(ui,"Project",&self.cli.project);
                    ui.label(if rollback{"Deactivate retry-bounds@1 for future runs. Receipts and earlier diffs stay available."}else{"Clear the project stop marker. This will not restart a run or reopen consumed holdout cases."});
                    ui.horizontal(|ui|{
                        if ui.button("Cancel").clicked(){self.dialog=None}
                        if ui.add_enabled(self.idle(),Button::new(if rollback{"Disable lesson"}else{"Clear stop"})).clicked(){self.launch(if rollback{Action::Rollback(self.data.reviewed())}else{Action::Resume},ctx)}
                    });
                }
                Dialog::Snapshot=>{
                    ui.heading("Source snapshot");
                    row(ui,"Core",self.cli.core().label());
                    row(ui,"Git branch",self.branch.as_deref().unwrap_or("Unavailable"));
                    row(ui,"Task","retry-v1 / retry");
                    row(ui,"Suite SHA-256",&diff::digest(diff::SUITE));
                    small(ui,"The desktop runs a pinned synthetic fixture. This readout only shows a branch when the trusted source root has a readable Git HEAD. It never switches branches or edits your checkout.");
                    if ui.button("Close").clicked(){self.dialog=None}
                }
                Dialog::Menu=>{
                    ui.heading("Local actions");
                    small(ui,"Use Ctrl K and enter one of these commands. No text reaches a shell or a model.");
                    ui.horizontal_wrapped(|ui|{
                        for name in ["run","replay","status","diff","inspect","checks","knowledge","skills","projects","providers","settings","pause","stop","resume","approve","reject","rollback"]{
                            if ui.button(format!("/{name}")).clicked(){
                                self.dialog=None;
                                self.command=name.into();
                                self.command(ctx);
                            }
                        }
                    });
                    small(ui,"/run follows the current session action. Approval, rejection, resume and rollback open a confirmation.");
                    if ui.button("Close").clicked(){self.dialog=None}
                }
            }
        });
        if response.should_close() {
            self.dialog = None
        }
    }
}
