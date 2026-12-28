//! Direct builds are separate from all offline, diagnostic and verifier actions.
//! Consent lives for one prompt in memory. No key is stored in a draft, ticket,
//! approval or activity message.
use super::*;

/// A queued review cannot run. Only an explicit confirmation can arm the
/// operation, and the worker consumes that value by move.
#[derive(Debug)]
pub struct Dispatch {
    pub session: Session,
    reviewed: String,
    pub understood: bool,
    confirmed: bool,
}

impl Dispatch {
    pub fn review(s: &Session) -> Res<Self> {
        let route = Route::parse(&s.scope.engine.provider)?;
        route.validate(&s.scope.engine.model)?;
        s.scope.engine.destination()?;
        check(
            route.direct()
                && !s.ticket.is_empty()
                && !s.packet.is_empty()
                && s.answer.is_empty()
                && s.candidate.is_empty(),
            "This is not a pending direct request.",
        )?;
        s.validate_routes()?;
        Ok(Self {
            session: s.clone(),
            reviewed: Self::fingerprint(s),
            understood: false,
            confirmed: false,
        })
    }
    fn fingerprint(s: &Session) -> String {
        json_hash(json!([
            s.consent(),
            s.scope.engine.provider,
            s.scope.engine.model,
            s.scope.engine.opencode,
            s.authorization,
            digest(&s.transport),
            s.scope.prompt,
            s.scope.storage,
            s.scope.root,
            s.dir
        ]))
    }
    pub fn confirm(&mut self) -> Res<()> {
        check(
            self.understood && !self.confirmed,
            "Review the selected source and accept this one provider charge before sending.",
        )?;
        check(Self::fingerprint(&self.session) == self.reviewed, DRIFT)?;
        self.confirmed = true;
        Ok(())
    }
    pub(crate) fn run(self, w: &mut Worker<'_>) -> Res<ResultPage> {
        check(
            self.understood && self.confirmed,
            "A direct request needs explicit approval.",
        )?;
        let mut s = self.session;
        check(Self::fingerprint(&s) == self.reviewed, DRIFT)?;
        w.note(0, "Checking the exact model, scope and one-use ticket")?;
        s.unchanged()?;
        let info = crate::paired::discover(&s.scope.engine.binding, &s.scope.storage)?;
        check(
            info.direct,
            "Direct API unavailable. No provider received files.",
        )?;
        check(
            owner::read_text(&s.path("handoff/request.json"), LIMIT)? == s.packet,
            DRIFT,
        )?;
        w.checkpoint()?;
        let ticket = owner::metadata(&s.path("ticket.json"), 65536)?;
        s.load_packet(&ticket)?;
        check(Self::fingerprint(&s) == self.reviewed, DRIFT)?;
        s.check_provider()?;
        let key_name = Route::parse(&s.scope.engine.provider)?
            .key_name()
            .ok_or(MISMATCH)?;
        let args = s.send_args()?;
        let (mut command, _image) =
            crate::paired::project_command(&s.scope.engine.binding, &s.dir)?;
        command.args(args.iter().skip(1)).stderr(Stdio::piped());
        let key=std::env::var(key_name).ok().filter(|k| (16..=512).contains(&k.len()) &&
            k.bytes().all(|b|b.is_ascii_alphanumeric()||b"_-.".contains(&b)))
            .ok_or_else(||format!("Provide {key_name} through your launch environment or use the reviewed terminal command. Nothing was sent."))?;
        command.env(key_name, key);
        w.checkpoint()?;
        let mut child = command
            .spawn()
            .map_err(|_| "The matched CLI did not start. No request was sent.")?;
        drop(command);
        let out = pipe(child.stdout.take().ok_or(MISMATCH)?);
        let err = pipe(child.stderr.take().ok_or(MISMATCH)?);
        (w.emit)(Progress::Sending);
        (w.emit)(Progress::Step(
            0,
            "Running project send and waiting for the provider".into(),
        ));
        let start = Instant::now();
        let mut abort = None;
        let code = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status.code().unwrap_or(-1);
            }
            if abort.is_none()
                && (w.cancel.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(70))
            {
                // The core checks the ticket during send. Invalidate this ticket
                // only, leaving unrelated projects and their stop flags alone.
                abort = Some(Instant::now());
                let _ = s.project(&["cancel", &s.ticket]);
            }
            if abort.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(INTERRUPTED.into());
            }
            thread::sleep(Duration::from_millis(30));
        };
        let read = |h: thread::JoinHandle<std::io::Result<Vec<u8>>>| -> Res<Vec<u8>> {
            h.join()
                .ok()
                .and_then(Result::ok)
                .filter(|v| v.len() <= LIMIT)
                .ok_or_else(|| INTERRUPTED.into())
        };
        let bytes = read(out)?;
        let problem = read(err)?;
        if abort.is_some() || w.cancel.load(Ordering::Acquire) {
            return Err(INTERRUPTED.into());
        }
        if code != 0 {
            return Err(send_error(&problem).into());
        }
        let result = owner::parse(std::str::from_utf8(&bytes).map_err(|_| MISMATCH)?)?;
        w.note(0, "Inspecting the one-call receipt, proposal and diff")?;
        s.load_proposal(Some(&result))?;
        w.checkpoint()?;
        Ok(ResultPage::Validated(s))
    }
}

pub const INTERRUPTED:&str="Request interrupted. A provider may already have received files or billed the call. No automatic retry or export.";
fn send_error(stderr: &[u8]) -> &'static str {
    let text = String::from_utf8_lossy(stderr);
    if text.contains("Set a valid") {
        "Provider key unavailable. Configure the selected variable for the sending process."
    } else if text.contains("Approval") || text.contains("consumed") || text.contains("changed") {
        "The CLI refused this ticket or approval. Review the current project and create a fresh request."
    } else if text.contains("HTTPS") {
        "HTTPS request failed. Check the key, network, exact model, supported parameters and account limit. A charge is possible. No retry."
    } else {
        "The CLI blocked this proposal. Check the response format, provider limits and edit scope. A charge is possible. No retry."
    }
}
impl Session {
    pub(super) fn check_provider(&self) -> Res<()> {
        let engine = &self.scope.engine;
        let route = Route::parse(&engine.provider)?;
        let table = self.simple(&["providers", "--role", "build"])?;
        let rows = table["providers"].as_array().ok_or(MISMATCH)?;
        let mut matching = rows.iter().filter(|p| p["id"] == engine.provider);
        let row = matching.next().ok_or(MISMATCH)?;
        check(
            matching.next().is_none()
                && row["project_build"] == "direct_api"
                && row["variable"] == route.key_name().ok_or(MISMATCH)?
                && format!(
                    "{}/chat/completions",
                    row["base_url"].as_str().ok_or(MISMATCH)?
                ) == engine.destination()?,
            MISMATCH,
        )
    }
    pub(super) fn load_transport(&mut self, receipt: &Value, public: &Value) -> Res<()> {
        let engine = &self.scope.engine;
        let route = Route::parse(&engine.provider)?;
        let body = owner::bounded(&self.path("handoff/transport.json"), 65536)?;
        let wire = owner::parse(&body)?;
        let approval = &receipt["direct"];
        let pin = approval["approval_sha256"]
            .as_str()
            .filter(|v| crate::runtime::valid_digest(v))
            .ok_or(MISMATCH)?;
        let meta = json!({"provider":engine.provider,"model":engine.model,"endpoint":engine.destination()?,
            "credential_env":route.key_name().ok_or(MISMATCH)?,"max_calls":1,"output":4096,"seconds":60,"tokens":50000,
            "first_request_sha256":digest(&body),"approval_sha256":pin});
        check(
            meta == *approval
                && meta == owner::metadata(&self.path("handoff/operator.json"), 8192)?
                && self.routes["build"]
                    == json!({"role":"build","provider":engine.provider,"model":engine.model,"seconds":60,
                "output":4096,"tokens":50000,"port":null,"endpoint":null})
                && public["profile"]
                    == json!({"backend":"direct","model":engine.model,"max_invocations":1,
                "max_files":self.scope.owner["editable"].as_array().ok_or(MISMATCH)?.len(),"max_changed_bytes":196608})
                && public.as_object().is_some_and(|v| v.len() == 9)
                && public["reply_format"]["changes"]
                    == json!([{"path":"<editable path>","content":"<full file with final newline>"}])
                && wire["model"] == engine.model
                && wire["stream"] == false
                && wire["response_format"] == json!({"type":"json_object"})
                && wire.get("tools").is_none()
                && wire.get("functions").is_none()
                && wire["messages"].as_array().is_some_and(|m| m.len() == 2)
                && wire["messages"][0]["role"] == "system"
                && wire["messages"][1]["role"] == "user"
                && owner::parse(wire["messages"][1]["content"].as_str().ok_or(MISMATCH)?)?
                    == *public
                && wire[if route == Route::DeepSeek {
                    "max_tokens"
                } else {
                    "max_completion_tokens"
                }] == 4096
                && (route != Route::OpenRouter || wire["provider"]["allow_fallbacks"] == false)
                && (route != Route::OpenAi || wire["store"] == false)
                && (route != Route::DeepSeek || wire["thinking"]["type"] == "disabled"),
            MISMATCH,
        )?;
        self.authorization = meta;
        self.transport = body;
        Ok(())
    }
    pub fn send_args(&self) -> Res<Vec<String>> {
        let approval = self.authorization["approval_sha256"]
            .as_str()
            .filter(|v| crate::runtime::valid_digest(v))
            .ok_or(MISMATCH)?;
        Ok(vec![
            path(&self.scope.engine.binding.path)?.into(),
            "--home".into(),
            path(&self.scope.storage)?.into(),
            "-p".into(),
            self.scope.project.clone(),
            "--json".into(),
            "project".into(),
            "send".into(),
            path(&self.path("plan"))?.into(),
            path(&self.path("handoff"))?.into(),
            "--expect".into(),
            approval.into(),
            "--allow-share".into(),
            "--allow-live".into(),
            "--allow-spend".into(),
            "--out".into(),
            path(&self.path("proposal"))?.into(),
        ])
    }
    /// Copied only after explicit operator review. Execution here always uses Command::args.
    pub fn terminal_preview(&self) -> Res<String> {
        let list = self.send_args()?;
        // Uncommon path characters may have different quoting semantics in
        // PowerShell and a POSIX terminal. Show inert JSON in that case.
        if !list.iter().all(|v| {
            v.chars()
                .all(|c| c.is_alphanumeric() || " -_/.:\\()".contains(c))
        }) {
            return serde_json::to_string(&list).map_err(|_| MISMATCH.into());
        }
        let prefix = if cfg!(windows) { "& " } else { "" };
        Ok(format!(
            "{prefix}{}",
            list.iter()
                .map(|v| format!("'{v}'"))
                .collect::<Vec<_>>()
                .join(" ")
        ))
    }
    pub(super) fn load_proposal_files(&mut self, received: Option<&Value>) -> Res<()> {
        let receipt = owner::metadata(&self.path("proposal/receipt.json"), 65536)?;
        if let Some(expected) = received {
            check(receipt == *expected, MISMATCH)?;
        }
        let answer = owner::read_text(&self.answer_path(), 1_200_000)?;
        let reply = owner::reply(&answer)?;
        let delta = owner::read_text(&self.path("proposal/candidate.diff"), 900_000)?;
        self.proposal = receipt;
        self.answer = answer;
        self.proposed_diff = delta;
        self.candidate = self.proposal["candidate_sha256"]
            .as_str()
            .filter(|v| crate::runtime::valid_digest(v))
            .ok_or(MISMATCH)?
            .into();
        self.check_proposal(&reply)
    }
    fn check_proposal(&self, reply: &Value) -> Res<()> {
        let r = &self.proposal;
        let mut files = self.scope.files.clone();
        let mut changes = Vec::new();
        let editable = self.scope.owner["editable"].as_array().ok_or(MISMATCH)?;
        for edit in reply["changes"].as_array().ok_or(MISMATCH)? {
            let name = edit["path"].as_str().ok_or(MISMATCH)?;
            let content = edit["content"].as_str().ok_or(MISMATCH)?;
            check(
                editable.iter().any(|v| v == name) && files.get(name).is_some_and(|x| x != content),
                MISMATCH,
            )?;
            files.insert(name.to_owned(), content.to_owned());
            changes.push(name);
        }
        changes.sort();
        let ah = json_hash(reply.clone());
        if self.scope.engine.codex() {
            return self.check_codex_proposal(reply, changes, files);
        }
        let turn = &r["turns"][0];
        let input = turn["input_tokens"]
            .as_u64()
            .filter(|v| (1..=50000).contains(v))
            .ok_or(MISMATCH)?;
        let output = turn["output_tokens"]
            .as_u64()
            .filter(|v| (1..=4096).contains(v))
            .ok_or(MISMATCH)?;
        let expected = json!({"schema":"kryzz.direct-proposal/v1","status":"unverified","ticket":self.ticket,
            "approved":false,"verified":false,"calls":1,"provider":self.scope.engine.provider,"model":self.scope.engine.model,
            "tokens":input+output,"cost_usd":null,"changes":changes,"answer_sha256":ah,
            "candidate_sha256":json_hash(json!(files)),"approval_sha256":self.authorization["approval_sha256"],
            "diff_sha256":digest(&self.proposed_diff),"turns":[{"turn":1,"request_sha256":digest(&self.transport),
            "answer_sha256":ah,"input_tokens":input,"output_tokens":output}]});
        check(
            reply["ticket"] == self.ticket
                && !self.proposed_diff.is_empty()
                && input + output <= 50000
                && expected == *r
                && r["candidate_sha256"] == self.candidate,
            MISMATCH,
        )
    }
    pub(super) fn verify_proposal_bytes(&self) -> Res<()> {
        check(
            owner::metadata(&self.path("proposal/receipt.json"), 65536)? == self.proposal
                && owner::read_text(&self.path("proposal/candidate.diff"), 900000)?
                    == self.proposed_diff
                && owner::read_text(&self.answer_path(), 1_200_000)? == self.answer,
            DRIFT,
        )?;
        self.check_proposal(&owner::reply(&self.answer)?)
    }
    pub(super) fn load_proposal(&mut self, received: Option<&Value>) -> Res<()> {
        check(
            self.scope.engine.proposal() && !self.authorization.is_null(),
            MISMATCH,
        )?;
        self.load_proposal_files(received)?;
        let v = self.app(&[
            "validate-reply",
            path(&self.path("plan"))?,
            path(&self.answer_path())?,
        ])?;
        check(
            v["state"] == "validated"
                && v["graded"] == false
                && v["ticket_consumed"] == false
                && v["ticket"] == self.ticket
                && v["source_sha256"] == self.scope.source_hash()
                && v["candidate_sha256"] == self.candidate
                && v["changes"] == self.proposal["changes"],
            MISMATCH,
        )
    }
}
