//! UI for a single operator-mediated Codex turn. No terminal command is
//! assembled from the receipt. Copy is limited to the approved request.
use super::*;
use crate::job::codex::{self, Native, Reply};
use std::fs;

pub(super) const OPERATOR: &str = "I confirmed ChatGPT sign-in and the active workspace in Codex.";
pub(super) const GRANTS: [&str; 4] = [
    "I verified OpenAI with ChatGPT, without a custom endpoint or proxy.",
    "Share only this reviewed request with the selected Codex model.",
    "I checked my allowance and accept usage or credits for one turn.",
    "Use an empty folder, read-only sandbox and no tools or integrations.",
];

pub(super) fn account(ui: &mut Ui, d: &mut Draft, locked: bool) -> Res<Option<Action>> {
    let mut request = false;
    let a = &mut d.account;
    panel(ui, |ui| {
        key(ui, "OFFICIAL CODEX CLI   /   ONE INTERACTIVE TURN");
        hint(ui,"Use a trusted terminal outside your project. Run codex login status and, if needed, codex login. Choose ChatGPT. Keep credentials and login output in Codex.");
        ui.add_space(5.);
        ui.add_enabled_ui(!locked,|ui|{
            let before=a.checked;
            ui.horizontal_wrapped(|ui|{
                ui.selectable_value(&mut a.checked,false,"Confirm in Codex");
                ui.selectable_value(&mut a.checked,true,"Check native CLI");
            });
            if a.checked!=before{a.forget();}
            if a.checked{
                let prior=(a.executable.clone(),a.pin.clone());
                line(ui,&mut a.executable,"Trusted native executable","Absolute path to codex.exe or codex");
                line(ui,&mut a.pin,"Independently verified SHA-256","64 hexadecimal characters");
                if prior.0!=a.executable || prior.1!=a.pin{a.forget();}
                hint(ui,"Default profile only. Never select a project file or package-manager shim. The check runs version, help and login status only.");
                if action(ui,"Check sign-in"){
                    a.forget();
                    request=true;
                }
            }else{
                ui.checkbox(&mut a.operator_confirmed,OPERATOR);
            }
        });
        if a.checked {
            if let Some(s) = a.observed.as_ref() {
                let header = format!(
                    "{}   /   {}",
                    s.state.to_uppercase(),
                    s.version.as_deref().unwrap_or("Version unavailable")
                );
                key(ui, &header);
                hint(ui, s.label());
            } else {
                hint(ui, "Sign-in has not been checked.");
            }
        } else if a.operator_confirmed {
            key(ui, "CONFIRMED BY YOU   /   NO MACHINE CHECK");
        } else {
            hint(ui,"Confirm only after checking your official client. Stop on an unknown or API-key login.");
        }
        hint(ui,"A login check cannot verify the provider. For Alibaba or any other custom default, use a fresh private CODEX_HOME and Confirm in Codex. Keep your normal profile unchanged.");
        hint(ui,"Quota and model access are unverified. Credits may apply. You submit the request yourself. Kryzz never uses an API key on this route.");
    });
    if request {
        let native = Native::new(&a.executable, &a.pin)?;
        if !d.root.as_os_str().is_empty() && native.executable.starts_with(&d.root) {
            return Err("Select your official Codex installation outside the source tree.".into());
        }
        return Ok(Some(Action::CodexStatus(d.cli.clone()?, native)));
    }
    Ok(None)
}

fn route_check(ui: &mut Ui, s: &Session) {
    key(ui, "REQUIRED ROUTE   /   BUILT-IN OPENAI");
    hint(ui,"Before sharing, start a new official Codex session with the arguments below. Check /status, /debug-config and all active settings. Verify ChatGPT, workspace, model and read-only permissions.");
    hint(ui,"A custom provider needs a separate clean CODEX_HOME. Stop on API-key auth, base URL or proxy overrides, enforced routing, tools, or any uncertainty. Never change a managed policy.");
    if let Ok(args) = codex::official_argv(&s.scope.engine.model) {
        artifact(
            ui,
            "INDIVIDUAL ARGUMENTS   /   NEVER PASTE JSON INTO A SHELL",
            &args.to_string(),
        );
    }
    if cfg!(windows) {
        hint(ui,"See READ-ME-FIRST.txt for the CMD example. The raw .5 receipt alone omits the provider settings.");
    }
}

fn identity(ui: &mut Ui, s: &Session) {
    let client = &s.authorization["client"];
    let login = if client["mode"] == "checked_cli" {
        format!(
            "ChatGPT sign-in checked   /   CLI {}",
            client["version"].as_str().unwrap_or_default()
        )
    } else {
        "ChatGPT sign-in confirmed by you   /   No machine check".to_owned()
    };
    key(ui, &s.scope.engine.label());
    hint(ui, &login);
    hint(
        ui,
        "Quota unknown   /   Credits may apply   /   No automatic submission",
    );
}
fn packet(ui: &mut Ui, s: &Session) {
    artifact(
        ui,
        "REQUEST SHA-256",
        s.authorization["request_sha256"]
            .as_str()
            .unwrap_or_default(),
    );
    artifact(
        ui,
        "APPROVAL SHA-256",
        s.authorization["approval_sha256"]
            .as_str()
            .unwrap_or_default(),
    );
    key(ui, &format!("REQUEST.JSON   /   {} BYTES", s.packet.len()));
    raw(ui, "codex-packet", &s.packet, 235.);
}
fn raw(ui: &mut Ui, id: &str, text: &str, height: f32) {
    // Wrap very long untrusted JSON lines without allocating one giant galley.
    let mut parts = Vec::new();
    for line in text.split('\n') {
        let mut start = 0;
        for (i, c) in line.char_indices() {
            if i - start + c.len_utf8() > 1100 {
                parts.push(&line[start..i]);
                start = i;
            }
        }
        parts.push(&line[start..]);
    }
    Frame::NONE
        .stroke((1., Color32::from_gray(65)))
        .inner_margin(6.)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt(id)
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.;
                    for line in parts {
                        ui.add(
                            Label::new(RichText::new(line).font(mono(12.5)))
                                .selectable(false)
                                .wrap(),
                        );
                    }
                });
        });
}

#[derive(Default)]
pub(super) struct Picker {
    pub(super) folder: String,
    choices: Vec<PathBuf>,
    visible: bool,
    returning: bool,
}
impl Picker {
    fn scan(&mut self) -> Res<()> {
        self.choices.clear();
        let dir = Path::new(self.folder.trim());
        if !codex::safe_reply(dir) {
            return Err("Use a private folder outside account data.".into());
        }
        owner::directory(dir)?;
        let list = fs::read_dir(dir).map_err(|_| "Cannot read the selected folder.")?;
        for entry in list.take(1025).flatten() {
            let p = entry.path();
            if p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json") || e.eq_ignore_ascii_case("jsonl"))
                && entry.file_type().is_ok_and(|t| t.is_file())
                && codex::safe_reply(&p)
            {
                self.choices.push(p);
            }
        }
        self.choices.sort();
        Ok(())
    }
    fn ui(&mut self, ui: &mut Ui, answer: &mut String, import: &mut String) -> Res<Option<Reply>> {
        key(ui, "RETURN ONE ANSWER   /   UNTRUSTED");
        hint(ui,"Paste just the JSON object or select a private UTF-8 file. No code fences or tool actions. Never paste login data.");
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.visible, false, "Paste JSON");
            ui.selectable_value(&mut self.visible, true, "Choose file");
        });
        if self.visible {
            let before = self.folder.clone();
            line(
                ui,
                &mut self.folder,
                "Private reply folder",
                "Absolute path outside your project",
            );
            if before != self.folder {
                self.choices.clear();
            }
            if ui.button("List JSON files").clicked() {
                self.scan()?;
            }
            ScrollArea::vertical()
                .id_salt("choose-answer")
                .max_height(100.)
                .show(ui, |ui| {
                    for path in &self.choices {
                        if ui
                            .selectable_label(
                                Path::new(import) == path,
                                path.file_name().unwrap_or_default().to_string_lossy(),
                            )
                            .clicked()
                        {
                            *import = display(path);
                        }
                    }
                });
            line(
                ui,
                import,
                "Selected file or full path",
                "answer.json or tool-free events.jsonl",
            );
            hint(ui,"The picker scans the first 1,025 entries. JSON up to 256 KiB or one complete JSONL turn up to 512 KiB.");
        } else {
            multi(ui, answer, "Full reply   /   256 KiB maximum", 4, true);
        }
        if action(ui, "Review returned answer") {
            let file = self.visible.then(|| PathBuf::from(import.trim()));
            let events = file.as_ref().is_some_and(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"))
            });
            return Reply::inspect(answer, file, events).map(Some);
        }
        Ok(None)
    }
}

pub(super) fn session(
    ui: &mut Ui,
    s: &Session,
    picker: &mut Picker,
    answer: &mut String,
    import: &mut String,
    status: &mut String,
) -> Res<Option<Action>> {
    if s.release.is_null() {
        panel(ui, |ui| {
            key(ui, "PREPARED   /   NOTHING SHARED");
            identity(ui, s);
            hint(ui,"Inspect the complete request. Authorization creates a local packet and starts a 60-minute return window.");
        });
        if action(ui, "Review Codex handoff") {
            return Ok(Some(Action::Handoff(s.clone(), [false; 4])));
        }
        route_check(ui, s);
        disclosed(ui, s);
        packet(ui, s);
        return Ok(None);
    }
    let left = s.remaining();
    if left == 0 {
        key(ui, "RETURN WINDOW CLOSED");
        hint(ui,"Do not submit or import this packet. Stop any external turn yourself and withdraw the ticket.");
        return Ok(None);
    }
    ui.ctx().request_repaint_after(Duration::from_secs(1));
    panel(ui, |ui| {
        key(
            ui,
            &format!(
                "AWAITING YOUR REPLY   /   {:02}:{:02} LEFT",
                left / 60,
                left % 60
            ),
        );
        identity(ui, s);
    });
    let exp = s.release["expires_unix"].as_u64().unwrap_or_default();
    let sec = exp % 86400;
    hint(ui,&format!("Import by {:02}:{:02}:{:02} UTC   /   Unix {exp}. Interrupt any external session in Codex yourself.",sec/3600,sec/60%60,sec%60));
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut picker.returning, false, "01   Submit in Codex");
        ui.selectable_value(&mut picker.returning, true, "02   Return answer");
    });
    ui.separator();
    if picker.returning {
        let response = picker.ui(ui, answer, import)?;
        return Ok(response.map(|r| Action::ImportCodex(s.clone(), r)));
    }
    hint(ui,"Open the official CLI yourself in an empty private folder outside this project. Check the reviewed model and read-only settings below. Stop on any tool, permission or account mismatch.");
    CollapsingHeader::new("Review required Codex arguments")
        .default_open(true)
        .show(ui, |ui| route_check(ui, s));
    hint(
        ui,
        "Submit only request.json as one turn. Clipboard history may retain a copy.",
    );
    if action(ui, "Copy approved request") {
        ui.ctx().copy_text(s.released_text()?.to_owned());
        *status = "Request copied   /   Submit in Codex".into();
    }
    CollapsingHeader::new("Inspect approved packet").show(ui, |ui| {
        artifact(
            ui,
            "APPROVED FILE",
            &display(&s.dir.join("packet/request.json")),
        );
        packet(ui, s);
    });
    Ok(None)
}
pub(super) fn approve(ui: &mut Ui, s: &Session) {
    identity(ui, s);
    route_check(ui, s);
    hint(ui, codex::NOTICE);
    hint(ui,"One human-operated turn. Use the official provider and your reviewed client in an empty folder. Disable all integrations and decline tool requests. The packet expires in one hour.");
    disclosed(ui, s);
    packet(ui, s);
}
pub(super) fn grants(ui: &mut Ui, checked: &mut [bool; 4]) -> bool {
    for (value, title) in checked.iter_mut().zip(GRANTS) {
        ui.checkbox(value, title);
    }
    checked.iter().all(|v| *v)
}
pub(super) fn inspect(ui: &mut Ui, s: &Session, r: &Reply) {
    key(ui, "UNVERIFIED   /   NO EXECUTION");
    artifact(ui, "TICKET", &s.ticket);
    if let Some(p) = &r.file {
        artifact(ui, "FILE", &display(p));
    }
    artifact(ui, "RAW SHA-256", &r.hash());
    hint(ui,&format!("{}   /   {} raw UTF-8 bytes. Review the entire return before importing. The CLI checks the original bytes again.",if r.events{"JSON Lines"}else{"JSON"},r.raw.len()));
    raw(ui, "untrusted-reply", &r.raw, 260.);
}
