//! Bounded, read-only projection of one trusted native engine stream.
//! See NATIVE_EVENTS.md for framing and the supervisor's responsibilities.
//! The offline CLI currently supplies no such stream.
use crate::{
    bridge::Phase,
    graph::{Agent, Failure, State},
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{BufRead, Read},
};

const MAX_BYTES: usize = 1024;
const MAX_FRAMES: u32 = 4096;
const CLOSED: &str = "Native event stream is closed.";
const INVALID: &str = "Invalid native event frame.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame<'a> {
    source: &'a str,
    run_id: &'a str,
    seq: u32,
    agent_id: &'a str,
    engine: &'a str,
    #[serde(borrow)]
    payload: Payload<'a>,
}

// Started, Step and Usage match rust-core/src/engine.rs. Only the trusted
// supervisor can finish and subsequently retire an invocation.
#[derive(Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
enum Payload<'a> {
    Started {
        role: &'a str,
    },
    Step {
        index: u32,
    },
    Usage {
        input_tokens: u32,
        output_tokens: u32,
    },
    Finished {
        outcome: &'a str,
    },
    Retired {},
}

#[derive(Clone, Debug)]
struct Child {
    engine: String,
    parent: Phase,
    state: State,
    retired: bool,
    last_step: Option<u32>,
    usage: Option<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub struct NativeEvents {
    run_id: String,
    seq: u32,
    closed: bool,
    children: BTreeMap<String, Child>,
}

impl NativeEvents {
    /// Bind a new stream to a run ID obtained independently of the frames.
    pub fn new(expected_run: &str) -> Result<Self, &'static str> {
        // rust-core's boundary::uid("r") encodes five random bytes.
        if !expected_run.strip_prefix("r-").is_some_and(|id| {
            id.len() == 10 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        }) {
            return Err("Invalid native run ID.");
        }
        Ok(Self {
            run_id: expected_run.to_owned(),
            seq: 0,
            closed: false,
            children: BTreeMap::new(),
        })
    }

    /// Read one bounded LF or CRLF record on a worker thread. False means
    /// clean EOF. The owner must arrange transport deadlines and cancellation.
    pub fn read_next(&mut self, reader: &mut impl BufRead) -> Result<bool, &'static str> {
        if self.closed {
            return Err(CLOSED);
        }
        let mut line = Vec::new();
        let mut limited = reader.take(MAX_BYTES as u64 + 1);
        match limited.read_until(b'\n', &mut line) {
            Err(_) => self.reject("Native event transport failed."),
            Ok(0) => self.finish().map(|()| false),
            Ok(_) if !line.ends_with(b"\n") => self.reject(INVALID),
            Ok(_) => self.ingest(&line).map(|()| true),
        }
    }

    /// Accept exactly one isolated record. Any bad frame invalidates this
    /// stream. Never log the rejected data or attempt to resynchronize.
    pub fn ingest(&mut self, frame: &[u8]) -> Result<(), &'static str> {
        if self.closed {
            return Err(CLOSED);
        }
        if self.seq >= MAX_FRAMES || frame.len() > MAX_BYTES {
            return self.reject("Native event limit exceeded.");
        }
        let body = match frame.strip_suffix(b"\n") {
            Some(line) => line.strip_suffix(b"\r").unwrap_or(line),
            None => frame,
        };
        // No arrays are valid, even where Serde would accept positional
        // representations of structs. Each record fits on one physical line.
        if body
            .iter()
            .any(|b| matches!(b, b'\r' | b'\n' | b'[' | b']'))
        {
            return self.reject(INVALID);
        }
        let Ok(frame) = serde_json::from_slice::<Frame<'_>>(body) else {
            return self.reject(INVALID);
        };
        if frame.source != "kryzz.engine.v1"
            || frame.run_id != self.run_id
            || frame.seq != self.seq + 1
            || !matches!(frame.engine, "native_opencode" | "direct_api" | "codex" | "claude")
            // Ten fixed-width slots bound memory and fit the two-row graph.
            || !matches!(frame.agent_id.as_bytes(), [b'N', b'0', b'1'..=b'9'] | b"N10")
        {
            return self.reject(INVALID);
        }
        if let Err(reason) = self.apply(frame) {
            return self.reject(reason);
        }
        self.seq += 1;
        Ok(())
    }

    fn apply(&mut self, frame: Frame<'_>) -> Result<(), &'static str> {
        if let Payload::Started { role } = frame.payload {
            if self.children.contains_key(frame.agent_id) {
                return Err("Duplicate native agent.");
            }
            let parent = match role {
                "build" => Phase::Build,
                // Both forms of advice are distinct from trusted verification.
                "critic" | "reviewer" => Phase::Critique,
                _ => return Err(INVALID),
            };
            self.children.insert(
                frame.agent_id.to_owned(),
                Child {
                    engine: frame.engine.to_owned(),
                    parent,
                    state: State::Running,
                    retired: false,
                    last_step: None,
                    usage: None,
                },
            );
            return Ok(());
        }
        let child = self.children.get_mut(frame.agent_id).ok_or(INVALID)?;
        if child.retired || child.engine != frame.engine {
            return Err("Invalid native agent transition.");
        }
        if matches!(frame.payload, Payload::Retired {})
            && matches!(child.state, State::Complete | State::Failed(Failure::Agent))
        {
            // Keep the slot reserved so a later start cannot reuse its identity.
            child.retired = true;
            return Ok(());
        }
        if child.state != State::Running {
            return Err("Invalid native agent transition.");
        }
        match frame.payload {
            Payload::Step { index } if child.last_step.is_none_or(|last| index > last) => {
                child.last_step = Some(index);
            }
            Payload::Usage {
                input_tokens,
                output_tokens,
            } => {
                // Never sum observations or turn tokens into progress or cost.
                child.usage = Some((input_tokens, output_tokens));
            }
            Payload::Finished {
                outcome: "completed",
            } => child.state = State::Complete,
            Payload::Finished { outcome: "failed" } => child.state = State::Failed(Failure::Agent),
            _ => return Err(INVALID),
        }
        Ok(())
    }

    /// Validate EOF without inferring success from a disconnect.
    pub fn finish(&mut self) -> Result<(), &'static str> {
        if self.closed {
            return Err(CLOSED);
        }
        if self.children.is_empty() || self.children.values().any(|c| c.state == State::Running) {
            return self.reject("Incomplete native event stream.");
        }
        self.closed = true;
        Ok(())
    }

    fn reject<T>(&mut self, reason: &'static str) -> Result<T, &'static str> {
        self.closed = true;
        self.children.clear();
        Err(reason)
    }

    /// Snapshot for Graph::reconcile. Primary stages remain CLI-owned.
    pub fn agents(&self) -> Vec<Agent> {
        self.children
            .iter()
            .filter(|(_, child)| !child.retired)
            .map(|(id, child)| Agent {
                id: id.clone(),
                parent: child.parent,
                state: child.state,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    // All test frames are synthetic. No command, adapter or provider runs.
    const RUN: &str = "r-0123456789";
    const START: &str = r#"{"event":"started","role":"build"}"#;
    const STEP: &str = r#"{"event":"step","index":0}"#;
    const USAGE: &str = r#"{"event":"usage","input_tokens":11,"output_tokens":17}"#;
    const DONE: &str = r#"{"event":"finished","outcome":"completed"}"#;
    const FAIL: &str = r#"{"event":"finished","outcome":"failed"}"#;
    const RETIRE: &str = r#"{"event":"retired"}"#;

    fn synthetic(seq: u32, id: &str, payload: &str) -> String {
        format!(
            r#"{{"source":"kryzz.engine.v1","run_id":"{RUN}","seq":{seq},"agent_id":"{id}","engine":"native_opencode","payload":{payload}}}"#
        )
    }

    fn started() -> NativeEvents {
        let mut events = NativeEvents::new(RUN).unwrap();
        assert!(events.agents().is_empty());
        events
            .ingest(synthetic(1, "N01", START).as_bytes())
            .unwrap();
        events
    }

    #[test]
    fn synthetic_interleaving_preserves_ids_roles_and_only_explicit_outcomes() {
        let mut events = started();
        for (seq, id, payload) in [
            (2, "N10", r#"{"event":"started","role":"reviewer"}"#),
            (3, "N02", r#"{"event":"started","role":"critic"}"#),
            (4, "N01", STEP),
            (5, "N10", USAGE),
        ] {
            events
                .ingest(synthetic(seq, id, payload).as_bytes())
                .unwrap();
        }
        let agents = events.agents();
        assert_eq!(agents.len(), 3);
        assert_eq!(
            agents
                .iter()
                .map(|c| (c.id.as_str(), c.parent))
                .collect::<Vec<_>>(),
            [
                ("N01", Phase::Build),
                ("N02", Phase::Critique),
                ("N10", Phase::Critique)
            ]
        );
        assert!(agents.iter().all(|c| c.state == State::Running));
        assert_eq!(events.children["N10"].usage, Some((11, 17)));
        for (seq, id, payload) in [(6, "N02", FAIL), (7, "N10", DONE), (8, "N01", DONE)] {
            events
                .ingest(synthetic(seq, id, payload).as_bytes())
                .unwrap();
        }
        events.finish().unwrap();
        assert_eq!(
            events.agents().iter().map(|c| c.state).collect::<Vec<_>>(),
            [
                State::Complete,
                State::Failed(Failure::Agent),
                State::Complete
            ]
        );
        assert!(events
            .ingest(synthetic(9, "N03", START).as_bytes())
            .is_err());
    }

    #[test]
    fn synthetic_stream_reconciles_ten_slots_without_preview_or_motion() {
        let mut events = NativeEvents::new(RUN).unwrap();
        let mut graph = crate::graph::Graph::default();
        let now = std::time::Instant::now();
        for seq in 1..=10 {
            let id = format!("N{:02}", 11 - seq);
            events
                .ingest(synthetic(seq, &id, START).as_bytes())
                .unwrap();
            graph.reconcile(events.agents(), now, true);
        }
        let frame = graph.frame(now, true);
        assert!(!frame.moving && !graph.synthetic && graph.preview.is_none());
        assert_eq!(frame.children.len(), 10);
        for (idx, child) in frame.children.iter().enumerate() {
            assert_eq!(child.id, format!("N{:02}", idx + 1));
            assert_eq!(child.status.state, State::Running);
        }
        events
            .ingest(synthetic(11, "N05", FAIL).as_bytes())
            .unwrap();
        graph.reconcile(events.agents(), now, true);
        let frame = graph.frame(now, true);
        assert_eq!(
            frame.children[4].status.state,
            State::Failed(Failure::Agent)
        );
        assert!(!frame.moving);
    }

    #[test]
    fn synthetic_strict_id_and_run_grammar() {
        for bad in [
            "",
            "r-ab",
            "r-012345678A",
            "r-012345678z",
            "job-0123456789",
            "r-01234567890",
        ] {
            assert!(NativeEvents::new(bad).is_err());
        }
        for id in [
            "", "A1", "N1", "n01", "N00", "N11", "N001", "N０１", "../", "N01 ",
        ] {
            let mut events = NativeEvents::new(RUN).unwrap();
            assert!(events.ingest(synthetic(1, id, START).as_bytes()).is_err());
        }
        for engine in ["native_opencode", "codex", "claude", "direct_api"] {
            let mut events = NativeEvents::new("r-a1b2c3d4e5").unwrap();
            let frame = synthetic(1, "N01", START)
                .replace(RUN, "r-a1b2c3d4e5")
                .replace("native_opencode", engine);
            events.ingest(frame.as_bytes()).unwrap();
        }
    }

    #[test]
    fn synthetic_invalid_frames_clear_and_close_the_stream() {
        let next = synthetic(2, "N01", STEP);
        for bad in [
            next.replace(RUN, "r-1000000000"),
            next.replace("kryzz.engine.v1", "preview"),
            next.replace("native_opencode", "codex"),
            synthetic(2, "N02", START).replace("native_opencode", "rules"),
            synthetic(2, "N02", START).replace("build", "verify"),
            synthetic(2, "N02", STEP),
            synthetic(2, "N01", START),
            synthetic(1, "N01", STEP),
            synthetic(3, "N01", STEP),
            next.replace(r#""seq":2"#, r#""seq":2,"seq":2"#),
            next.replace(r#""index":0"#, r#""index":0,"index":0"#),
            next.replace(r#""step""#, r#""step","event":"step""#),
            next.replace(r#""step""#, r#"{"step":null}"#),
            next.replace(r#""index":0"#, r#""index":-1"#),
            next.replace(r#""index":0"#, r#""index":0,"percent":100"#),
            next.replace(r#""seq":2"#, r#""seq":2,"text":"untrusted""#),
            next.replace(STEP, r#"["step",0]"#),
            next.replace(STEP, r#"{"event":"approved"}"#),
            next.replace(STEP, r#"{"event":"finished","outcome":"verified"}"#),
            next.replace(STEP, USAGE).replace("11", "4294967296"),
            next.replace(STEP, USAGE).replace("17", "true"),
            next.replace(STEP, USAGE).replace("11", "1.5"),
            format!("{next}{next}"),
            format!("{next}\n\n"),
            next.replace('{', "{\n"),
        ] {
            let mut events = started();
            assert!(events.ingest(bad.as_bytes()).is_err(), "{bad}");
            assert!(events.agents().is_empty());
            assert_eq!(events.ingest(next.as_bytes()), Err(CLOSED));
        }
    }

    #[test]
    fn synthetic_retirement_requires_a_terminal_outcome_and_reserves_identity() {
        assert!(started()
            .ingest(synthetic(2, "N01", RETIRE).as_bytes())
            .is_err());
        for outcome in [DONE, FAIL] {
            let mut events = started();
            events
                .ingest(synthetic(2, "N01", outcome).as_bytes())
                .unwrap();
            assert_eq!(events.agents().len(), 1);
            for invalid in [
                synthetic(3, "N02", RETIRE),
                synthetic(3, "N01", RETIRE).replace("native_opencode", "codex"),
                synthetic(3, "N01", r#"{"event":"retired","text":"invalid"}"#),
            ] {
                assert!(events.clone().ingest(invalid.as_bytes()).is_err());
            }
            events
                .ingest(synthetic(3, "N01", RETIRE).as_bytes())
                .unwrap();
            assert!(events.agents().is_empty());
            events.clone().finish().unwrap();
            for replay in [START, STEP, USAGE, DONE, FAIL, RETIRE] {
                assert!(events
                    .clone()
                    .ingest(synthetic(4, "N01", replay).as_bytes())
                    .is_err());
            }
            events
                .ingest(synthetic(4, "N02", START).as_bytes())
                .unwrap();
            assert_eq!(events.agents().len(), 1);
            assert_eq!(events.agents()[0].id, "N02");
        }
    }

    #[test]
    fn synthetic_replays_after_step_or_terminal_are_invalid() {
        for (first, replay) in [(STEP, STEP), (DONE, START), (FAIL, DONE), (FAIL, USAGE)] {
            let mut events = started();
            events
                .ingest(synthetic(2, "N01", first).as_bytes())
                .unwrap();
            assert!(events
                .ingest(synthetic(3, "N01", replay).as_bytes())
                .is_err());
        }
    }

    #[test]
    fn synthetic_bounded_reader_requires_complete_records_and_terminal_status() {
        let start = synthetic(1, "N01", START);
        let done = synthetic(2, "N01", DONE);
        let mut events = NativeEvents::new(RUN).unwrap();
        let mut stream = Cursor::new(format!("{start}\r\n{done}\n"));
        assert!(events.read_next(&mut stream).unwrap());
        assert!(events.read_next(&mut stream).unwrap());
        assert!(!events.read_next(&mut stream).unwrap());
        assert_eq!(events.agents()[0].state, State::Complete);
        for bad in [String::new(), start] {
            let mut stream = Cursor::new(bad);
            let mut events = NativeEvents::new(RUN).unwrap();
            assert!(events.read_next(&mut stream).is_err());
            assert!(events.agents().is_empty());
        }
        for bad in [String::new(), done] {
            let mut stream = Cursor::new(bad);
            let mut events = started();
            assert!(events.read_next(&mut stream).is_err());
            assert!(events.agents().is_empty());
        }
        let mut oversized = Cursor::new(vec![b'x'; MAX_BYTES * 8]);
        let mut events = started();
        assert!(events.read_next(&mut oversized).is_err());
        assert_eq!(oversized.position(), MAX_BYTES as u64 + 1);
    }

    #[test]
    fn synthetic_frame_and_run_limits_are_inclusive() {
        let frame = synthetic(1, "N01", START);
        let mut events = NativeEvents::new(RUN).unwrap();
        events
            .ingest(format!("{frame:MAX_BYTES$}").as_bytes())
            .unwrap();
        let mut oversized = NativeEvents::new(RUN).unwrap();
        assert!(oversized
            .ingest(format!("{frame:MAX_BYTES$} ").as_bytes())
            .is_err());
        for seq in 2..=MAX_FRAMES {
            events
                .ingest(synthetic(seq, "N01", USAGE).as_bytes())
                .unwrap();
        }
        assert!(events
            .ingest(synthetic(MAX_FRAMES + 1, "N01", DONE).as_bytes())
            .is_err());
        assert!(events.agents().is_empty());
    }
}
