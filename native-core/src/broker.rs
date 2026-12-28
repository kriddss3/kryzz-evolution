use crate::{
    events::Feed,
    safety::*,
    tools::{self, Call},
    wire::*,
};
use serde_json::json;
use std::time::Instant;
#[derive(Clone)]
pub struct Route {
    pub provider: String,
    pub model: String,
    pub seconds: u64,
    pub steps: u64,
    pub tokens: u64,
    pub output: u64,
}
impl Route {
    pub fn fixture(steps: u64, model: &str) -> Self {
        Self {
            provider: "fixture".into(),
            model: model.into(),
            steps,
            seconds: 75,
            tokens: 24000,
            output: 4096,
        }
    }
    pub fn profile(&self) -> V {
        json!({"role":"build","provider":"native","model":format!("{}/{}",self.provider,self.model),"seconds":self.seconds,"tokens":self.tokens,"output":self.output})
    }
    pub fn validate(&self) -> R<()> {
        crate::network::Endpoint::model(&self.provider)?;
        crate::network::validate_model(&self.model)?;
        ensure(
            (2..=8).contains(&self.steps)
                && (1..=90).contains(&self.seconds)
                && (1..=8192).contains(&self.output)
                && (self.output..=100000).contains(&self.tokens),
            "invalid_role_budget",
        )
    }
}
pub struct Broker<'a> {
    pub route: &'a Route,
    pub packet: &'a V,
    pub prompt: String,
    pub history: Vec<Call>,
    seen: usize,
    failed: usize,
    started: Instant,
    session: Option<String>,
    message: Option<String>,
    step: u64,
    stops: Vec<String>,
    input: u64,
    output: u64,
    cost: Option<f64>,
    turns: Vec<V>,
    finished: bool,
}
impl<'a> Broker<'a> {
    pub fn new(route: &'a Route, packet: &'a V, refs: Option<&V>) -> R<Self> {
        let mut task = json!({"task":packet["task"],"selected":obj(&packet["source"])?.keys().collect::<Vec<_>>(),"project_notes":packet["project_notes"],"advice":packet["advice"]});
        if let Some(r) = refs {
            task["untrusted_references"] = r.clone();
        }
        let prompt = format!(
            "Work on this approved task in the current directory.\n{}",
            ascii(&task)
        );
        ensure(prompt.len() <= 32768, "task_limit")?;
        Ok(Self {
            route,
            packet,
            prompt,
            history: vec![],
            seen: 0,
            failed: 0,
            started: Instant::now(),
            session: None,
            message: None,
            step: 0,
            stops: vec![],
            input: 0,
            output: 0,
            cost: Some(0.0),
            turns: vec![],
            finished: false,
        })
    }
    pub fn init(&self) -> R<V> {
        Ok(
            json!({"type":"run","files":self.packet["source"],"model":self.route.model,
     "config":tools::configuration(self.packet,&self.route.model,self.route.steps)?,"prompt":self.prompt,"fixture":self.route.provider=="fixture"}),
        )
    }
    fn sanitized(&self, r: &V) -> R<V> {
        ensure(
            r["model"] == self.route.model && r["stream"] == true,
            "unexpected_model",
        )?;
        let rows = arr(&r["messages"])?;
        ensure(
            rows.len() >= 2
                && rows[0]["role"] == "system"
                && txt(&rows[0]["content"])?.starts_with(tools::SYSTEM)
                && rows[1]["role"] == "user"
                && txt(&rows[1]["content"])?.trim() == self.prompt,
            "unexpected_context",
        )?;
        let mut messages = vec![
            json!({"role":"system","content":tools::SYSTEM}),
            json!({"role":"user","content":self.prompt}),
        ];
        let mut rest = &rows[2..];
        if rest
            .last()
            .is_some_and(|v| v["role"] == "assistant" && v["tool_calls"].is_null())
        {
            rest = &rest[..rest.len() - 1];
        }
        ensure(
            rest.len() == 2 * self.history.len(),
            "unexpected_tool_history",
        )?;
        for (pair, call) in rest.as_chunks::<2>().0.iter().zip(&self.history) {
            let (a, t) = (&pair[0], &pair[1]);
            let prior = arr(&a["tool_calls"])?;
            ensure(
                a["role"] == "assistant"
                    && prior.len() == 1
                    && prior[0]["id"] == call.wire["id"]
                    && t["role"] == "tool"
                    && t["tool_call_id"] == call.wire["id"],
                "invalid_tool_chain",
            )?;
            let text = txt(&t["content"])?;
            clean(text, 65536)?;
            messages.push(json!({"role":"assistant","content":null,"tool_calls":[call.wire]}));
            messages.push(json!({"role":"tool","tool_call_id":call.wire["id"],"content":text}));
        }
        let schemas = if self.turns.len() + 1 < self.route.steps as usize {
            tools::schemas(self.packet, &r["tools"])?
        } else {
            vec![]
        };
        let req = json!({"messages":messages,"tools":schemas});
        ensure(ascii(&req).len() <= 131072, "context_limit")?;
        Ok(req)
    }
    fn request(&mut self, r: &V, feed: &mut Feed, ask: impl FnOnce(&V, u64, u64) -> R<V>) -> R<V> {
        let turn = self.turns.len() as u64 + 1;
        ensure(!self.finished && turn <= self.route.steps, "step_limit")?;
        let input = self.sanitized(r)?;
        let reserve = ascii(&input).len() as u64 + 256 + 64 * arr(&input["messages"])?.len() as u64;
        let cap = self.route.output.min(
            self.route
                .tokens
                .saturating_sub(self.input + self.output + reserve),
        );
        ensure(cap > 0, "insufficient_context_budget")?;
        feed.emit("request", json!({"turn":turn}))?;
        let data = ask(&input, cap, turn)?;
        ensure(
            data.get("error").is_none()
                && data["model"] == self.route.model
                && arr(&data["choices"])?.len() == 1,
            "model_or_protocol_mismatch",
        )?;
        let u = &data["usage"];
        let n = u["prompt_tokens"].as_u64().ok_or("usage_required")?;
        let m = u["completion_tokens"].as_u64().ok_or("usage_required")?;
        ensure(
            n > 0
                && m > 0
                && m <= cap
                && n <= self.route.tokens
                && self.input + self.output + n + m <= self.route.tokens,
            "token_cap",
        )?;
        let cost = if u["cost"].is_null() {
            None
        } else {
            Some(
                u["cost"]
                    .as_f64()
                    .filter(|x| (0.0..1e6).contains(x))
                    .ok_or("invalid_cost")?,
            )
        };
        self.input += n;
        self.output += m;
        self.cost = self.cost.zip(cost).map(|(a, b)| a + b);
        let usage = json!({"input_tokens":n,"output_tokens":m,"cost_usd":cost});
        let choice = &data["choices"][0];
        let m = &choice["message"];
        let reason = txt(&choice["finish_reason"])?;
        ensure(
            m["role"] == "assistant" && m["refusal"].is_null() && m["function_call"].is_null(),
            "unexpected_reply",
        )?;
        let delta = match reason {
            "tool_calls" => {
                let calls = arr(&m["tool_calls"])?;
                ensure(
                    turn < self.route.steps && calls.len() == 1,
                    "one_tool_then_stop",
                )?;
                let call = tools::call(self.packet, &calls[0])?;
                ensure(
                    !self.history.iter().any(|c| c.wire["id"] == call.wire["id"]),
                    "duplicate_tool_id",
                )?;
                let mut c = call.wire.clone();
                c["index"] = 0.into();
                self.history.push(call);
                json!({"role":"assistant","tool_calls":[c]})
            }
            "stop" => {
                ensure(
                    m["tool_calls"].is_null() || m["tool_calls"] == json!([]),
                    "unexpected_tool",
                )?;
                clean(txt(&m["content"])?, 4096)?;
                self.finished = true;
                json!({"role":"assistant","content":"Session complete."})
            }
            _ => return Err("incomplete_generation"),
        };
        self.turns.push(
            json!({"request_sha256":digest(&input),"result_sha256":digest(&data),"usage":usage}),
        );
        feed.emit("response", json!({"turn":turn,"usage":usage}))?;
        tools::streamed(&self.route.model, delta, reason, &usage)
    }
    pub fn handle(
        &mut self,
        row: V,
        feed: &mut Feed,
        ask: impl FnOnce(&V, u64, u64) -> R<V>,
    ) -> R<Option<V>> {
        if row["type"] == "request" {
            return self.request(&row["request"], feed, ask).map(Some);
        }
        ensure(row["type"] == "event", "unknown_frame")?;
        let session = txt(&row["session"])?;
        let msg = txt(&row["message"])?;
        ensure(
            !session.is_empty()
                && !msg.is_empty()
                && self.session.get_or_insert_with(|| session.to_owned()) == session,
            "session_changed",
        )?;
        let event = txt(&row["event"])?;
        if event == "step_start" {
            self.step += 1;
            ensure(
                self.message.is_none() && self.step <= self.route.steps,
                "overlapping_steps",
            )?;
            self.message = Some(msg.into());
            return Ok(None);
        }
        ensure(self.message.as_deref() == Some(msg), "unmatched_step")?;
        match event {
            "tool_use" => {
                let call = self.history.get(self.seen).ok_or("unrequested_tool")?;
                let status = txt(&row["status"])?;
                ensure(
                    self.step == self.seen as u64 + 1
                        && row["call"] == call.wire["id"]
                        && row["tool"] == call.wire["function"]["name"]
                        && matches!(status, "completed" | "error"),
                    "tool_event_mismatch",
                )?;
                self.seen += 1;
                self.failed += usize::from(status == "error");
                feed.emit("tool",json!({"tool":row["tool"],"target":call.target,"turn":self.seen,"status":status}))?;
            }
            "step_finish" => {
                self.message = None;
                self.stops.push(txt(&row["reason"])?.into());
            }
            "text" => {}
            _ => return Err("unknown_event"),
        }
        Ok(None)
    }
    pub fn finish(&self) -> R<V> {
        ensure(
            self.finished
                && self.message.is_none()
                && self.step as usize == self.turns.len()
                && self.seen == self.history.len()
                && self.turns.len() == self.seen + 1
                && self
                    .stops
                    .iter()
                    .map(String::as_str)
                    .eq(std::iter::repeat_n("tool-calls", self.seen).chain(["stop"])),
            "incomplete_tool_evidence",
        )?;
        Ok(
            json!({"route":self.route.profile(),"service":self.route.provider,"fixture":self.route.provider=="fixture","steps":self.step,"turns":self.turns,"tool_calls":self.seen,
    "tool_errors":self.failed,"calls":if self.route.provider=="fixture"{0}else{self.step},"input_sha256":hash(&self.prompt),
    "usage":{"input_tokens":self.input,"output_tokens":self.output,"cost_usd":self.cost},"elapsed_ms":self.started.elapsed().as_millis()}),
        )
    }
}
