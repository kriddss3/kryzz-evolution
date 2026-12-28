//! Strict subset of the non-interactive Codex JSONL protocol. Only a single
//! completed answer is returned. Never retain diagnostics, item text or IDs
//! in the summary, even if a later line invalidates the entire stream.
use crate::{
    parse,
    snapshot::{safe_text, Reply, MAX_BYTES},
};
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::HashSet;

const MAX_STREAM: usize = 512 * 1024;
const MAX_ANSWER: usize = 256 * 1024;
const MAX_EVENTS: usize = 64;

fn fields(value: &Value, expected: &[&str]) -> bool {
    value.as_object().is_some_and(|obj| {
        obj.len() == expected.len() && expected.iter().all(|key| obj.contains_key(*key))
    })
}

fn id(value: &Value) -> Option<&str> {
    let text = value.as_str()?;
    ((1..=128).contains(&text.len())
        && text.as_bytes()[0].is_ascii_alphanumeric()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    .then_some(text)
}

fn line(raw: &str) -> Option<Value> {
    // str::lines already removed LF or CRLF. No BOM, empty lines, terminal
    // escapes, progress messages or additional JSON values on a line.
    if !raw.starts_with('{') || !raw.ends_with('}') || raw.chars().any(char::is_control) {
        return None;
    }
    parse(raw.as_bytes()).ok()
}

fn answer(text: &str) -> Option<Value> {
    if text.len() > MAX_ANSWER || text.starts_with('\u{feff}') {
        return None;
    }
    let value = parse(text.as_bytes()).ok()?;
    Reply::parse(value.clone()).ok()?;
    let changes = value["changes"].as_array()?;
    if !(1..=12).contains(&changes.len()) {
        return None;
    }
    // The caller still checks this ticket and the allowed edit scope against
    // its frozen plan. Check decoded strings here, including escaped controls.
    let mut paths = HashSet::new();
    let mut total = 0;
    for change in changes {
        let path = change["path"].as_str()?;
        let content = change["content"].as_str()?;
        safe_text(path, 170).ok()?;
        safe_text(content, 48 * 1024).ok()?;
        total += content.len();
        if path.chars().any(char::is_control)
            || !paths.insert(path.to_ascii_lowercase())
            || !content.ends_with('\n')
            || content.replace("\r\n", "\n").contains('\r')
            || total > MAX_BYTES
        {
            return None;
        }
    }
    Some(value)
}

fn summary(usage: &Value, count: usize) -> Option<Value> {
    let input = usage["input_tokens"].as_u64()?;
    let output = usage["output_tokens"].as_u64()?;
    let cached = usage["cached_input_tokens"].as_u64()?;
    let reasoning = usage["reasoning_output_tokens"].as_u64()?;
    // Newer CLI versions additionally report prompt-cache writes. Validate
    // them as a subset of input and export only the four documented counters.
    let writes = usage.get("cache_write_input_tokens");
    if usage.as_object()?.len() != 4 + usize::from(writes.is_some())
        || !(1..=8192).contains(&output)
        || !(1..=100_000 - output).contains(&input)
        || cached > input
        || reasoning > output
        || writes.is_some_and(|n| n.as_u64().is_none_or(|w| w > input - cached))
    {
        return None;
    }
    Some(json!({
        "input_tokens":input, "output_tokens":output,
        "cached_input_tokens":cached, "reasoning_output_tokens":reasoning,
        "event_count":count
    }))
}

fn decode(bytes: &[u8]) -> Option<(Value, Value)> {
    if bytes.len() > MAX_STREAM {
        return None;
    }
    let mut stream = std::str::from_utf8(bytes).ok()?.lines().map(line);
    let thread = stream.next()??;
    if !fields(&thread, &["type", "thread_id"]) || thread["type"] != "thread.started" {
        return None;
    }
    id(&thread["thread_id"])?;
    let turn = stream.next()??;
    if !fields(&turn, &["type"]) || turn["type"] != "turn.started" {
        return None;
    }

    let mut ids = HashSet::new();
    // Codex emits completed reasoning summaries and assistant messages
    // directly. Started or updated items may signal tools and are forbidden.
    for count in 3..MAX_EVENTS {
        let event = stream.next()??;
        if !fields(&event, &["type", "item"]) || event["type"] != "item.completed" {
            return None;
        }
        let item = &event["item"];
        if !ids.insert(id(&item["id"])?.to_owned()) {
            return None;
        }
        let text = item["text"].as_str()?;
        let simple = fields(item, &["id", "type", "text"]);
        match item["type"].as_str()? {
            "reasoning" if simple => {
                safe_text(text, 8192).ok()?;
                if text.contains('\r') {
                    return None;
                }
            }
            "agent_message"
                if simple
                    || (fields(item, &["id", "type", "text", "phase"])
                        && item["phase"] == "final_answer") =>
            {
                let terminal = stream.next()??;
                if !fields(&terminal, &["type", "usage"])
                    || terminal["type"] != "turn.completed"
                    || stream.next().is_some()
                {
                    return None;
                }
                return Some((answer(text)?, summary(&terminal["usage"], count + 1)?));
            }
            _ => return None,
        }
    }
    None
}

pub(super) fn parse_events(bytes: &[u8]) -> Result<(Value, Value)> {
    // Deliberately discard all parser and provider diagnostics at this boundary.
    decode(bytes).context("Invalid or incomplete Codex event stream.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply() -> Value {
        json!({"ticket":"job-0123456789","changes":[{"path":"index.html","content":"<p>One</p>\n"}]})
    }

    fn sample() -> Vec<Value> {
        vec![
            json!({"type":"thread.started","thread_id":"fixture-thread"}),
            json!({"type":"turn.started"}),
            json!({"type":"item.completed","item":{
                "id":"item_1","type":"agent_message","text":reply().to_string()}}),
            json!({"type":"turn.completed","usage":{
                "input_tokens":120,"cached_input_tokens":40,"output_tokens":60,"reasoning_output_tokens":20}}),
        ]
    }

    fn wire(rows: &[Value]) -> String {
        rows.iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn blocked(raw: impl AsRef<[u8]>) {
        let error = parse_events(raw.as_ref()).unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "Invalid or incomplete Codex event stream."
        );
    }

    fn reasoning(id: usize) -> Value {
        json!({"type":"item.completed","item":{
            "id":format!("summary_{id}"),"type":"reasoning","text":"Synthetic summary."}})
    }

    #[test]
    fn documented_stream_returns_only_the_reply_and_five_counts() {
        let mut rows = sample();
        let mut expected = rows[3]["usage"].clone();
        expected["event_count"] = json!(4);
        for ending in ["", "\n", "\r\n"] {
            let text =
                wire(&rows).replace('\n', if ending.is_empty() { "\n" } else { ending }) + ending;
            let (answer, stats) = parse_events(text.as_bytes()).unwrap();
            assert_eq!(answer, reply());
            assert_eq!(stats, expected);
        }
        rows[3]["usage"]["cache_write_input_tokens"] = json!(12);
        rows[2]["item"]["phase"] = json!("final_answer");
        rows.insert(2, reasoning(0));
        expected["event_count"] = json!(5);
        let (answer, stats) = parse_events(wire(&rows).as_bytes()).unwrap();
        assert_eq!(answer, reply());
        assert_eq!(stats, expected);
    }

    #[test]
    fn exactly_one_thread_turn_answer_and_terminal_in_order() {
        for index in 0..4 {
            let mut missing = sample();
            missing.remove(index);
            blocked(wire(&missing));
            let mut repeated = sample();
            repeated.insert(index, repeated[index].clone());
            blocked(wire(&repeated));
            let mut reordered = sample();
            reordered.swap(index, (index + 1) % 4);
            blocked(wire(&reordered));
        }
        let mut rows = sample();
        rows.insert(3, reasoning(1));
        blocked(wire(&rows));
        rows.swap(2, 3);
        rows[2]["item"]["id"] = json!("item_1");
        blocked(wire(&rows));
        for bad in [
            Value::Null,
            json!(""),
            json!("a\nb"),
            json!("x".repeat(129)),
        ] {
            let mut rows = sample();
            rows[0]["thread_id"] = bad.clone();
            blocked(wire(&rows));
            let mut rows = sample();
            rows[2]["item"]["id"] = bad;
            blocked(wire(&rows));
        }
    }

    #[test]
    fn rejects_tools_partial_messages_unknown_fields_and_error_diagnostics() {
        for kind in [
            "command_execution",
            "file_change",
            "mcp_tool_call",
            "web_search",
            "collab_tool_call",
            "todo_list",
            "error",
            "other",
        ] {
            let mut rows = sample();
            let mut item = reasoning(0);
            item["item"]["type"] = json!(kind);
            rows.insert(2, item);
            blocked(wire(&rows));
        }
        for event in [
            "turn.failed",
            "error",
            "item.started",
            "item.updated",
            "warning",
        ] {
            let mut rows = sample();
            rows.insert(2, json!({"type":event,"message":"private diagnostic"}));
            blocked(wire(&rows));
        }
        for phase in [json!("commentary"), json!("partial_answer"), Value::Null] {
            let mut rows = sample();
            rows[2]["item"]["phase"] = phase;
            blocked(wire(&rows));
        }
        for index in 0..4 {
            let mut rows = sample();
            rows[index]["unexpected"] = json!("private diagnostic");
            blocked(wire(&rows));
        }
        let mut rows = sample();
        rows[2]["item"]["tool_calls"] = json!([]);
        blocked(wire(&rows));
    }

    #[test]
    fn all_usage_counters_must_be_bounded_consistent_integers() {
        for field in [
            "input_tokens",
            "cached_input_tokens",
            "output_tokens",
            "reasoning_output_tokens",
        ] {
            let mut rows = sample();
            rows[3]["usage"].as_object_mut().unwrap().remove(field);
            blocked(wire(&rows));
        }
        for (field, invalid) in [
            ("input_tokens", json!(0)),
            ("input_tokens", json!(99_999)),
            ("output_tokens", json!(8193)),
            ("output_tokens", json!(0)),
            ("cached_input_tokens", json!(121)),
            ("cached_input_tokens", json!(-1)),
            ("cache_write_input_tokens", json!(81)),
            ("cache_write_input_tokens", Value::Null),
            ("reasoning_output_tokens", json!(61)),
            ("reasoning_output_tokens", json!(1.5)),
            ("output_tokens", json!(true)),
            ("input_tokens", json!("120")),
            ("input_tokens", json!(u64::MAX)),
            ("unexpected", json!(0)),
        ] {
            let mut rows = sample();
            rows[3]["usage"][field] = invalid;
            blocked(wire(&rows));
        }
    }

    #[test]
    fn rejects_duplicate_keys_non_json_lines_extra_data_and_controls() {
        let text = wire(&sample());
        for raw in [
            text.replacen('{', r#"{"type":"thread.started","#, 1),
            text.replace("\"usage\":{", "\"usage\":{\"input_tokens\":120,"),
            text.replace("\"input_tokens\":120", "\"input_tokens\":1e999"),
            text.replacen('\n', "\n\n", 1),
            format!("\u{feff}{text}"),
            format!("{text}\n\n"),
            format!("{text}\nprivate diagnostic"),
            format!("{text}\n{{}}"),
            format!("{text}\u{001b}[0m"),
            format!("{text}\n{text}"),
        ] {
            blocked(raw);
        }
        blocked([0xff, 0xfe]);
        let mut rows = sample();
        rows.insert(2, reasoning(0));
        rows[2]["item"]["text"] = json!("hidden\u{001b}[31m");
        blocked(wire(&rows));
    }

    #[test]
    fn validates_the_embedded_reply_and_rejects_control_text_after_decoding() {
        let valid = reply().to_string();
        for invalid in [
            valid.replacen('{',r#"{"ticket":"job-0123456789","#,1),
            valid.replace("<p>One</p>",r"hidden\u001b[0m"),
            valid.replace("index.html",r"index\u0000.html"),
            valid.replace("<p>One</p>",r"hidden\u202e"),
            format!("{valid}{{}}"), format!("{valid}{}"," ".repeat(MAX_ANSWER)),
            json!({"ticket":"job-0123456789","changes":[]}).to_string(),
            json!({"ticket":"job-0123456789","changes":[reply()["changes"][0],reply()["changes"][0]]}).to_string(),
            "private diagnostic".into(),
        ] {
            let mut rows=sample();
            rows[2]["item"]["text"]=json!(invalid);
            blocked(wire(&rows));
        }
    }

    #[test]
    fn bounds_the_entire_stream_each_summary_and_the_event_count() {
        blocked(vec![b' '; MAX_STREAM + 1]);
        let mut rows = sample();
        rows.insert(2, reasoning(0));
        rows[2]["item"]["text"] = json!("word ".repeat(1700));
        blocked(wire(&rows));
        let mut rows = sample();
        rows.splice(2..2, (0..MAX_EVENTS - 4).map(reasoning));
        assert_eq!(
            parse_events(wire(&rows).as_bytes()).unwrap().1["event_count"],
            MAX_EVENTS
        );
        rows.insert(2, reasoning(MAX_EVENTS));
        blocked(wire(&rows));
    }
}
