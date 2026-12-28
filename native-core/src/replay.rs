//! Host-only golden model transcript. No Docker, application code or accounts are invoked.
use crate::{
    broker::{Broker, Route},
    events::Feed,
    safety, tools,
    wire::*,
};
use serde_json::json;
pub fn mock_request(b: &Broker<'_>) -> V {
    let mut rows = vec![
        json!({"role":"system","content":format!("{}\nadditional CLI metadata",tools::SYSTEM)}),
        json!({"role":"user","content":b.prompt}),
    ];
    for call in &b.history {
        rows.push(json!({"role":"assistant","tool_calls":[call.wire]}));
        rows.push(json!({"role":"tool","tool_call_id":call.wire["id"],"content":"File saved"}));
    }
    let tools = ["read", "edit", "write", "shell", "subagent"]
        .map(|name| json!({"type":"function","function":{"name":name}}));
    json!({"type":"request","request":{"model":b.route.model,"messages":rows,"tools":tools,"stream":true}})
}
pub fn golden() -> R<V> {
    parse(include_bytes!("../contracts/native.contract.json"))
}
pub fn run(stream: bool) -> R<V> {
    let v = golden()?;
    let route = Route::fixture(2, txt(&v["model"])?);
    let mut b = Broker::new(&route, &v["packet"], None)?;
    let mut feed = Feed::new(route.profile(), route.steps, true, stream)?;
    feed.stage("build")?;
    let mut after = v["packet"]["source"].clone();
    for (i, answer) in arr(&v["completions"])?.iter().enumerate() {
        let mut event = json!({"type":"event","event":"step_start","session":"fixture","message":i.to_string()});
        let denied = |_: &V, _: u64, _: u64| Err("unexpected_request");
        b.handle(event.clone(), &mut feed, denied)?;
        b.handle(mock_request(&b), &mut feed, |_, _, _| Ok(answer.clone()))?;
        if i == 0 {
            let call = b.history.first().ok_or("missing_call")?;
            let args = parse(txt(&call.wire["function"]["arguments"])?)?;
            after[&call.target] = args["content"].clone();
            b.handle(json!({"type":"event","event":"tool_use","message":i.to_string(),"session":"fixture","tool":"write","status":"completed","call":call.wire["id"]}),&mut feed,denied)?;
        }
        event["event"] = "step_finish".into();
        event["reason"] = if i == 0 { "tool-calls" } else { "stop" }.into();
        b.handle(event, &mut feed, denied)?;
    }
    let proof = b.finish()?;
    let (reply, diff) = safety::reply(
        &json!({"ticket":"case","source":v["packet"]["source"],"task":v["packet"]["task"]}),
        &after,
    )?;
    ensure(reply == v["expected"], "golden_reply_mismatch")?;
    feed.stage("complete")?;
    Ok(
        json!({"schema":"kryzz.native-result/v1","kind":"replay","status":"simulated_protocol","grade":null,"proof":proof,"feed":feed.at(0),"approved":false,"reply":reply,"diff_sha256":hash(&diff),"diff":diff}),
    )
}
