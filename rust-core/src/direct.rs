//! Direct coding proposals. A saved route never authorizes disclosure or spend.
//! Every network operation consumes a durable reservation before dispatch.
mod http;
#[cfg(all(test, target_os = "linux"))]
mod tests;

use crate::{
    apps, chat, digest, dump, library, now, parse, providers, read, sha, slug,
    snapshot::{self, Files, Plan, Reply},
    uid, workspace, write_new, Project,
};
use anyhow::{ensure, Context, Result};
use clap::Args;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Args)]
pub struct SendArgs {
    plan: PathBuf,
    /// Reviewed, local directory from project prompt.
    job: PathBuf,
    /// direct.approval_sha256 after checking provider, data and limits.
    #[arg(long)]
    expect: String,
    /// Consent to transmit this exact selected packet to this service.
    #[arg(long)]
    allow_share: bool,
    /// Consent to the explicit number of real API requests.
    #[arg(long)]
    allow_live: bool,
    /// Accept possible API charges, including a failed or interrupted call.
    #[arg(long)]
    allow_spend: bool,
    /// New directory for the unverified answer, diff and usage receipt.
    #[arg(long)]
    out: PathBuf,
}

#[derive(Clone, Copy, Serialize)]
pub(crate) struct Service {
    provider: &'static str,
    endpoint: &'static str,
    credential_env: &'static str,
}

const SERVICES: [Service; 3] = [
    Service {
        provider: "openrouter",
        endpoint: "https://openrouter.ai/api/v1/chat/completions",
        credential_env: "OPENROUTER_API_KEY",
    },
    Service {
        provider: "deepseek",
        endpoint: "https://api.deepseek.com/chat/completions",
        credential_env: "DEEPSEEK_API_KEY",
    },
    Service {
        provider: "openai",
        endpoint: "https://api.openai.com/v1/chat/completions",
        credential_env: "OPENAI_API_KEY",
    },
];

pub(crate) fn service(id: &str) -> Option<Service> {
    SERVICES.into_iter().find(|s| s.provider == id)
}

pub fn capabilities() -> Value {
    json!({"schema":"kryzz.direct/v1","services":SERVICES,"approval_required":true,
        "tools":false,"max_calls":2,"max_request_bytes":65536,"max_response_bytes":524288,
        "max_seconds":90,"max_tokens":100000,"max_output":8192,
        "transport_requires_docker":false,"verification_requires_docker":true,
        "credential_source":"process_environment","live_tested":false})
}

pub(crate) fn routes(p: &Project) -> Result<Value> {
    let routes = providers::routes(p)?;
    let build = providers::Route::from_saved(&routes["build"])?;
    ensure!(
        routes["critic"]["provider"] == "rules"
            && routes["reviewer"]["provider"] == "rules"
            && service(build.provider()).is_some(),
        "Choose a direct OpenRouter, DeepSeek or OpenAI build and both rules roles."
    );
    chat::validate_model(build.provider(), build.model())?;
    Ok(routes)
}

struct Order {
    service: Service,
    model: String,
    calls: u32,
    tokens: u32,
    output: u32,
    seconds: u64,
}

fn number(v: &Value) -> Result<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .context("Invalid direct API limits.")
}

impl Order {
    fn load(p: &Project, limits: &Value) -> Result<Self> {
        let routes = routes(p)?;
        let build = &routes["build"];
        let calls = number(&limits["max_calls"])?;
        ensure!(
            (1..=2).contains(&calls) && limits["routes_sha256"] == digest(&routes),
            "The selected route or budget has changed."
        );
        Ok(Self {
            service: service(build["provider"].as_str().unwrap())
                .context("Unknown direct service.")?,
            model: build["model"].as_str().unwrap().to_owned(),
            calls,
            tokens: number(&build["tokens"])?,
            output: number(&build["output"])?,
            seconds: number(&build["seconds"])?.into(),
        })
    }

    fn body(&self, packet: &Value, prior: Option<&Value>, spent: u32) -> Result<Vec<u8>> {
        let body = chat::request(
            self.service.provider,
            &self.model,
            packet,
            prior,
            self.output,
        )?;
        let bytes = serde_json::to_vec(&body)?;
        // Charge one unit per input byte plus a framing allowance before
        // dispatch. Verify provider-reported counts separately on return.
        ensure!(
            bytes.len() <= 65536
                && bytes.len() + 512 + self.output as usize + spent as usize
                    <= self.tokens as usize,
            "Request exceeds the approved token reserve. Reduce scope or review a new budget."
        );
        Ok(bytes)
    }

    fn approval(&self, packet: &Value, first: &[u8], limits: &Value, file_hash: &str) -> Value {
        let mut v = json!(self.service);
        v["model"] = json!(self.model);
        v["max_calls"] = json!(self.calls);
        v["seconds"] = json!(self.seconds);
        v["tokens"] = json!(self.tokens);
        v["output"] = json!(self.output);
        v["first_request_sha256"] = json!(sha(first));
        v["approval_sha256"] = json!(digest(&json!([
            "kryzz.direct/v1",
            v,
            packet["ticket"],
            file_hash,
            limits,
            crate::engine_id()
        ])));
        v
    }
}

pub(crate) fn encoded(v: &Value) -> Result<Vec<u8>> {
    let mut b = serde_json::to_vec_pretty(v)?;
    b.push(b'\n');
    Ok(b)
}

pub(crate) fn prepare(
    p: &mut Project,
    plan: &Plan,
    out: &Path,
    keys: &[String],
    brief: &workspace::Brief,
) -> Result<Value> {
    p.check()?;
    ensure!(
        workspace::bound(p, plan)? == brief.limits["scope_sha256"],
        "Review the scope again."
    );
    let target = plan.destination(p, out)?;
    let order = Order::load(p, &brief.limits)?;
    let id = uid("job");
    ensure!(
        p.data["apps"]["tickets"].get(&id).is_none(),
        "Ticket collision."
    );
    let profile = json!({"backend":"direct","model":order.model,"max_invocations":order.calls,
        "max_files":plan.owner.editable.len(),"max_changed_bytes":brief.limits["max_changed_bytes"]});
    let mut packet = apps::packet(plan, &id, &json!([]), &brief.advice, &profile)?;
    packet["task"]["steps"]
        .as_array_mut()
        .context("Missing steps.")?
        .push(json!(brief.message));
    if !keys.is_empty() {
        packet["library"] = json!(library::context(p, keys, 8192)?);
    }
    let first = order.body(&packet, None, 0)?;
    let request = encoded(&packet)?;
    ensure!(
        request.len() <= 1_100_000,
        "Request exceeds the project limit."
    );
    let file_hash = sha(&request);
    let direct = order.approval(&packet, &first, &brief.limits, &file_hash);
    let used = brief
        .advice
        .iter()
        .map(|r| format!("{}@{}", r["key"].as_str().unwrap(), r["version"]))
        .collect::<Vec<_>>();
    let build = &routes(p)?["build"];
    let mut ticket = json!({"id":id,"task":plan.owner.id,"state":"prepared","issued":now(),
        "backend":"direct","context":apps::context(p)?,"public_sha256":digest(&packet),
        "build_route":build,"project_prompt":brief.limits,"direct":direct,"used":used,
        "request_sha256":file_hash,"calls_reserved":0,"turns":[]});
    if !keys.is_empty() {
        ticket["library_keys"] = json!(keys);
        ticket["library_sha256"] = json!(digest(&packet["library"]));
    }
    let receipt = json!({"schema":"kryzz.project-prompt/v1","id":id,"route":build,"direct":direct,
        "calls":0,"budget":brief.limits,"request_sha256":file_hash,"public_sha256":ticket["public_sha256"],
        "used":used,"references":keys});
    p.data["apps"]["tickets"][&id] = ticket;
    p.save_with("direct-prepared", &id, || {
        snapshot::fresh(&target)?;
        write_new(&target.join("request.json"), &request)?;
        write_new(&target.join("transport.json"), &first)?;
        write_new(&target.join("operator.json"), &encoded(&direct)?)
    })?;
    Ok(receipt)
}

pub(crate) fn verify_selection(
    p: &Project,
    plan: &Plan,
    ticket: &Value,
    packet: &Value,
) -> Result<usize> {
    let (_, bytes) = workspace::verify(p, plan, ticket)?;
    ensure!(
        ticket["task"] == plan.owner.id
            && ticket["context"] == apps::context(p)?
            && ticket["public_sha256"] == digest(packet)
            && packet["source"] == json!(plan.files)
            && packet["task"]["editable"] == json!(plan.owner.editable)
            && packet["ticket"] == ticket["id"],
        "Project or request changed after preparation."
    );
    if let Some(keys) = ticket.get("library_keys") {
        let keys: Vec<String> = serde_json::from_value(keys.clone())?;
        let fresh = library::context(p, &keys, 8192)?;
        ensure!(
            packet["library"] == json!(fresh) && ticket["library_sha256"] == digest(&fresh),
            "Selected references changed. Prepare another request."
        );
    } else {
        ensure!(packet.get("library").is_none(), "Unselected library data.");
    }
    Ok(bytes)
}

pub(crate) fn validate(plan: &Plan, id: &str, reply: &Value, max_bytes: usize) -> Result<Files> {
    let files = plan.apply(Reply::parse(reply.clone())?, id)?;
    ensure!(
        plan.changes(&files)
            .iter()
            .map(|k| files[k].len())
            .sum::<usize>()
            <= max_bytes,
        "Proposed changes exceed the approved byte limit."
    );
    Ok(files)
}

pub(crate) fn send(p: &mut Project, args: &SendArgs) -> Result<Value> {
    send_with(p, args, &http::Transport::default())
}

fn send_with(p: &mut Project, args: &SendArgs, transport: &http::Transport) -> Result<Value> {
    p.check()?;
    ensure!(args.allow_share && args.allow_live && args.allow_spend,
        "Review the packet, provider and limits. Explicit sharing, live and spending approval are required.");
    let plan = Plan::load_work(p, &args.plan)?;
    let target = plan.destination(p, &args.out)?;
    let folder = snapshot::local(&args.job)?;
    snapshot::outside(&target, &folder)?;
    snapshot::check_tree(
        &folder,
        &[
            "request.json".into(),
            "transport.json".into(),
            "operator.json".into(),
        ],
    )?;
    let raw = read(&folder.join("request.json"), 1_100_000)?;
    let packet = parse(&raw)?;
    let id = packet["ticket"]
        .as_str()
        .context("Missing direct ticket.")?
        .to_owned();
    slug(&id)?;
    let ticket = &p.data["apps"]["tickets"][&id];
    ensure!(
        ticket["state"] == "prepared"
            && ticket["backend"] == "direct"
            && ticket["calls_reserved"] == 0
            && ticket["request_sha256"] == sha(&raw),
        "Direct ticket missing, consumed or modified."
    );
    let max_bytes = verify_selection(p, &plan, ticket, &packet)?;
    let limits = &ticket["project_prompt"];
    let order = Order::load(p, limits)?;
    let first = order.body(&packet, None, 0)?;
    let approval = order.approval(&packet, &first, limits, &sha(&raw));
    ensure!(
        ticket["direct"] == approval
            && approval["approval_sha256"] == args.expect
            && read(&folder.join("transport.json"), 65536)? == first
            && read(&folder.join("operator.json"), 8192)? == encoded(&approval)?,
        "Approval does not match the reviewed packet, service or budget."
    );
    let credential = transport.credential(order.service)?;
    let end = Instant::now() + Duration::from_secs(order.seconds);
    let mut spent = 0u32;
    let mut prior = None;
    let result = (|| {
        for i in 1..=order.calls {
            p.check()?;
            let frozen = Plan::load_work(p, &args.plan)?;
            verify_selection(p, &frozen, &p.data["apps"]["tickets"][&id], &packet)?;
            let body = order.body(&packet, prior.as_ref(), spent)?;
            ensure!(
                Instant::now() < end && !credential.in_bytes(&body),
                "Direct request blocked before dispatch."
            );
            let ticket = &mut p.data["apps"]["tickets"][&id];
            ticket["calls_reserved"] = json!(i);
            ticket["state"] = json!("sending");
            // A crash, cancellation or ambiguous HTTP error must not make a
            // previously submitted job eligible to send again.
            p.save("direct-reserved", &id)?;
            let request_hash = sha(&body);
            let bytes = transport.post(p, &id, order.service, &credential, body, end)?;
            ensure!(!credential.in_bytes(&bytes), "Provider reply rejected.");
            let (answer, input, output) =
                chat::response(order.service.provider, &order.model, &bytes, order.output)
                    .map_err(|_| {
                        anyhow::anyhow!("Provider reply rejected. A call may have been billed.")
                    })?;
            ensure!(
                !credential.in_bytes(dump(&answer).as_bytes()),
                "Provider reply rejected."
            );
            spent = spent
                .checked_add(input)
                .and_then(|x| x.checked_add(output))
                .filter(|&n| n <= order.tokens)
                .context("Reported usage exceeds the authorized budget.")?;
            let files = validate(&frozen, &id, &answer, max_bytes).map_err(|_| {
                anyhow::anyhow!("Provider proposed invalid or out-of-scope changes.")
            })?;
            let ticket = &mut p.data["apps"]["tickets"][&id];
            let turn = json!({"turn":i,"request_sha256":request_hash,"answer_sha256":digest(&answer),
                "input_tokens":input,"output_tokens":output});
            ticket["turns"]
                .as_array_mut()
                .context("Invalid direct ticket.")?
                .push(turn);
            p.check()?;
            ensure!(Instant::now() < end, "Direct deadline reached.");
            if i < order.calls {
                prior = Some(answer);
                continue;
            }
            let frozen = Plan::load_work(p, &args.plan)?;
            let ticket = &p.data["apps"]["tickets"][&id];
            verify_selection(p, &frozen, ticket, &packet)?;
            ensure!(
                frozen.destination(p, &args.out)? == target,
                "Output changed."
            );
            let delta = apps::diff(&frozen, &files)?;
            let proposal = json!({"schema":"kryzz.direct-proposal/v1","status":"unverified",
                "ticket":id,"approved":false,"verified":false,"calls":i,"provider":order.service.provider,
                "model":order.model,"tokens":spent,"cost_usd":null,"turns":ticket["turns"],
                "answer_sha256":digest(&answer),"candidate_sha256":digest(&files),
                "diff_sha256":sha(&delta),"changes":frozen.changes(&files),"approval_sha256":args.expect});
            let ticket = &mut p.data["apps"]["tickets"][&id];
            ticket["proposal"] = proposal.clone();
            ticket["answer_sha256"] = proposal["answer_sha256"].clone();
            ticket["state"] = json!("pending");
            ensure!(Instant::now() < end, "Direct deadline reached.");
            p.save_with("direct-proposed", &id, || {
                snapshot::fresh(&target)?;
                write_new(&target.join("answer.json"), &encoded(&answer)?)?;
                write_new(&target.join("candidate.diff"), delta.as_bytes())?;
                write_new(&target.join("receipt.json"), &encoded(&proposal)?)
            })?;
            return Ok(proposal);
        }
        anyhow::bail!("No authorized calls.")
    })();
    if result.is_err() {
        // Reload before recording an error so a speculative in-memory answer
        // or a concurrent withdrawal can never be accidentally committed.
        let _ = mark_blocked(p, &id);
    }
    result
}

fn mark_blocked(p: &Project, id: &str) -> Result<()> {
    let mut fresh = Project::open(p.root.parent().context("No private home.")?, &p.name)?;
    if fresh.data["apps"]["tickets"][id]["state"] == "sending" {
        fresh.data["apps"]["tickets"][id]["state"] = json!("blocked");
        fresh.save("direct-blocked", id)?;
    }
    Ok(())
}
