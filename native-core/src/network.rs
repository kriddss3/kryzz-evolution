//! Only these five fixed HTTPS paths can leave the trusted host.
use crate::{limit::Limit, safety::matches, wire::*};
use serde_json::json;
use std::{sync::mpsc, thread, time::Duration};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    DeepSeek,
    OpenAI,
    Groq,
    Web,
    Images,
}
impl Endpoint {
    pub fn model(id: &str) -> R<Self> {
        match id {
            "deepseek" => Ok(Self::DeepSeek),
            "openai" => Ok(Self::OpenAI),
            "groq" => Ok(Self::Groq),
            _ => Err("unsupported_native_provider"),
        }
    }
    pub fn search(id: &str) -> R<Self> {
        match id {
            "web" => Ok(Self::Web),
            "images" => Ok(Self::Images),
            _ => Err("unsupported_search"),
        }
    }
    pub fn url(self) -> &'static str {
        match self {
            Self::DeepSeek => "https://api.deepseek.com/chat/completions",
            Self::Groq => "https://api.groq.com/openai/v1/chat/completions",
            Self::OpenAI => "https://api.openai.com/v1/chat/completions",
            Self::Web => "https://api.parallel.ai/v1/search",
            Self::Images => "https://api.parallel.ai/v1/images/search",
        }
    }
    pub fn variable(self) -> &'static str {
        match self {
            Self::DeepSeek => "DEEPSEEK_API_KEY",
            Self::Groq => "GROQ_API_KEY",
            Self::OpenAI => "OPENAI_API_KEY",
            Self::Web | Self::Images => "PARALLEL_API_KEY",
        }
    }
    pub fn is_search(self) -> bool {
        matches!(self, Self::Web | Self::Images)
    }
    pub fn completion(self, model: &str, input: &V, cap: u64) -> R<V> {
        ensure(
            !self.is_search() && (1..=8192).contains(&cap),
            "invalid_completion",
        )?;
        let mut data = json!({"model":model,"messages":input["messages"],"stream":false});
        if !arr(&input["tools"])?.is_empty() {
            data["tools"] = input["tools"].clone();
        }
        if self == Self::DeepSeek {
            data["thinking"] = json!({"type":"disabled"});
            data["max_tokens"] = cap.into();
        } else {
            data["max_completion_tokens"] = cap.into();
        }
        Ok(data)
    }
}
pub fn catalog() -> V {
    let rows = |items: &[&str], parse: fn(&str) -> R<Endpoint>| {
        items
            .iter()
            .filter_map(|id| {
                parse(id)
                    .ok()
                    .map(|e| json!({"id":id,"url":e.url(),"variable":e.variable()}))
            })
            .collect::<Vec<_>>()
    };
    json!({"schema":"kryzz.native-catalog/v1","build":rows(&["deepseek","openai","groq"],Endpoint::model),"research":rows(&["web","images"],Endpoint::search),"account":"direct_api_only","automatic_fallback":false})
}
pub fn validate_model(s: &str) -> R<()> {
    ensure(
        s.len() <= 140
            && matches(
                s,
                r"^[A-Za-z0-9][A-Za-z0-9._:-]*(?:/[A-Za-z0-9][A-Za-z0-9._:-]*){0,7}$",
            )
            && !s.contains("..")
            && !s
                .to_lowercase()
                .split(['/', ':'])
                .any(|v| matches!(v, "auto" | "auto-router" | "auto-route" | "cloud")),
        "explicit_model_required",
    )?;
    crate::safety::clean(s, 140)
}
struct Request {
    url: &'static str,
    header: &'static str,
    value: String,
    body: String,
    cap: usize,
    timeout: Duration,
}
fn https(req: Request) -> R<(u16, Vec<u8>)> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .max_response_header_size(32768)
        .timeout_global(Some(req.timeout))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut response = agent
        .post(req.url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header(req.header, req.value.as_str())
        .send(req.body.as_bytes())
        .map_err(|_| "https_failed")?;
    let status = response.status().as_u16();
    ensure(status == 200, "service_rejected")?;
    let data = response
        .body_mut()
        .with_config()
        .limit(req.cap as u64)
        .read_to_vec()
        .map_err(|_| "response_limit")?;
    Ok((status, data))
}
fn exchange(
    e: Endpoint,
    payload: V,
    key: String,
    limit: Limit,
    send: impl FnOnce(Request) -> R<(u16, Vec<u8>)>,
) -> R<V> {
    ensure(
        (1..=4096).contains(&key.len()) && key.bytes().all(|x| x.is_ascii_graphic()),
        "invalid_api_variable",
    )?;
    let body = payload.to_string();
    ensure(key.len() < 8 || !body.contains(&key), "key_in_request")?;
    let cap = if e.is_search() { 262144 } else { 524288 };
    let (header, value) = if e.is_search() {
        ("x-api-key", key.clone())
    } else {
        ("Authorization", format!("Bearer {key}"))
    };
    let timeout = limit
        .left()?
        .min(Duration::from_secs(if e.is_search() { 15 } else { 90 }));
    let (status, data) = send(Request {
        url: e.url(),
        header,
        value,
        body,
        cap,
        timeout,
    })?;
    ensure(
        status == 200 && !data.is_empty() && data.len() <= cap,
        "service_rejected",
    )?;
    let result = parse(&data)?;
    // Chat providers encode arguments as nested JSON strings. Inspect the decoded
    // argument object too, before a tool delta can cross into the container.
    if !e.is_search()
        && key.len() >= 8
        && let Some(calls) = result["choices"][0]["message"]["tool_calls"].as_array()
    {
        for call in calls {
            let args = parse(txt(&call["function"]["arguments"])?)?;
            ensure(!args.to_string().contains(&key), "key_reflected")?;
        }
    }
    let rendered = result.to_string();
    ensure(
        key.len() < 8
            || (!rendered.contains(&key) && !String::from_utf8_lossy(&data).contains(&key)),
        "key_reflected",
    )?;
    ensure(
        result.is_object() && result.get("error").is_none(),
        "invalid_service_response",
    )?;
    Ok(result)
}
pub fn post(e: Endpoint, payload: V, limit: Limit) -> R<V> {
    limit.left()?;
    let key = std::env::var(e.variable()).map_err(|_| "missing_selected_api_variable")?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = tx.send(exchange(e, payload, key, limit, https));
    });
    limit.receive(&rx)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routing_and_headers() {
        for (e, url, key) in [
            (
                Endpoint::OpenAI,
                "https://api.openai.com/v1/chat/completions",
                "OPENAI_API_KEY",
            ),
            (
                Endpoint::Groq,
                "https://api.groq.com/openai/v1/chat/completions",
                "GROQ_API_KEY",
            ),
            (
                Endpoint::DeepSeek,
                "https://api.deepseek.com/chat/completions",
                "DEEPSEEK_API_KEY",
            ),
            (
                Endpoint::Web,
                "https://api.parallel.ai/v1/search",
                "PARALLEL_API_KEY",
            ),
            (
                Endpoint::Images,
                "https://api.parallel.ai/v1/images/search",
                "PARALLEL_API_KEY",
            ),
        ] {
            let body = if e.is_search() {
                json!({"objective":"Find accessible menu examples"})
            } else {
                e.completion(
                    "example",
                    &json!({"messages":[],"tools":[{"type":"function"}]}),
                    500,
                )
                .unwrap()
            };
            let value = exchange(e, body.clone(), "sample".into(), Limit::seconds(4), |req| {
                assert_eq!(req.url, url);
                assert_eq!(e.variable(), key);
                assert_eq!(parse(req.body).unwrap(), body);
                if e.is_search() {
                    assert_eq!(req.header, "x-api-key");
                    assert_eq!(req.value, "sample");
                } else {
                    assert_eq!(req.header, "Authorization");
                    assert!(req.value.ends_with("sample"));
                    assert_eq!(
                        body[if e == Endpoint::DeepSeek {
                            "max_tokens"
                        } else {
                            "max_completion_tokens"
                        }],
                        500
                    );
                }
                Ok((200, b"{}".to_vec()))
            })
            .unwrap();
            assert_eq!(value, json!({}));
        }
    }
    #[test]
    fn key_reflection_and_http_errors() {
        for (status, data) in [
            (200, br#"{"k":"sample\u002dvalue"}"#.to_vec()),
            (200, vec![b'x'; 262145]),
            (307, b"{}".to_vec()),
            (429, b"{}".to_vec()),
            (200, vec![]),
            (200, br#"{"error":"x"}"#.to_vec()),
        ] {
            assert!(
                exchange(
                    Endpoint::Web,
                    json!({}),
                    "sample-value".into(),
                    Limit::seconds(5),
                    |_| Ok((status, data))
                )
                .is_err()
            );
        }
    }
    #[test]
    fn nested_reflection_is_blocked() {
        let data = json!({"choices":[{"message":{"tool_calls":[{"function":{"arguments":r#"{"content":"sample\u002dvalue"}"#}}]}}]});
        assert!(
            exchange(
                Endpoint::DeepSeek,
                json!({}),
                "sample-value".into(),
                Limit::seconds(4),
                |_| Ok((200, data.to_string().into_bytes()))
            )
            .is_err()
        );
    }
    #[test]
    fn no_unknown_routes_or_auto_models() {
        for s in ["orcarouter", "alibaba", "local", "manual"] {
            assert!(Endpoint::model(s).is_err());
        }
        for s in [
            "",
            "../a",
            "a/auto",
            "foo:cloud",
            "https://example.org",
            "-model",
        ] {
            assert!(validate_model(s).is_err());
        }
    }
}
