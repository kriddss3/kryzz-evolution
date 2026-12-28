//! One invocation, one bounded operation. No background server or automatic fallback.
mod broker;
mod docker;
mod events;
mod limit;
mod network;
mod parallel;
mod replay;
mod safety;
mod tools;
mod wire;
mod workshop;
use crate::{
    broker::{Broker, Route},
    events::Feed,
    limit::Limit,
    network::Endpoint,
    wire::*,
};
use serde_json::json;
use std::{collections::BTreeMap, io::Read, process::ExitCode};

const HELP: &str = "kryzz-native-engine 0.4.0    /    OpenCode and Parallel
  catalog                              list the native API subset offline
  replay [--events]                    offline portable protocol vector
  probe --image ID --worker-sha256 HEX check pinned Linux sandbox
  demo --image ID --worker-sha256 HEX --grader ID [--events]
                                       real OpenCode, handwritten replies, Docker checks
  run --image ID --worker-sha256 HEX --provider ID --model MODEL
      --seconds N --tokens N --output N --steps N --max-calls N
      --allow-native --allow-live --allow-spend [--share-references] [--events]
                                       stdin exchange/v2, ungraded candidate only
  research web|images --dry-run         stdin public query JSON, offline preview
  research web|images --allow-live --allow-search --allow-spend --max-search-calls 1
                                       one paid search, public query JSON only
IDs are local sha256:... image pins. See README for exact JSON and limits.";
struct Args(BTreeMap<String, String>);
impl Args {
    fn parse(a: &[String], flags: &str, opts: &str) -> R<Self> {
        let mut args = BTreeMap::new();
        let mut it = a.iter();
        while let Some(k) = it.next() {
            let name = k.strip_prefix("--").ok_or("unknown_argument")?;
            let val = if flags.split_whitespace().any(|n| n == name) {
                String::new()
            } else if opts.split_whitespace().any(|n| n == name) {
                it.next()
                    .filter(|x| !x.is_empty() && x.len() <= 192 && !x.starts_with('-'))
                    .ok_or("missing_value")?
                    .clone()
            } else {
                return Err("unknown_argument");
            };
            ensure(args.insert(name.into(), val).is_none(), "duplicate_option")?;
        }
        Ok(Self(args))
    }
    fn has(&self, k: &str) -> bool {
        self.0.contains_key(k)
    }
    fn get(&self, k: &str) -> R<&str> {
        self.0.get(k).map(String::as_str).ok_or("missing_parameter")
    }
    fn n(&self, k: &str) -> R<u64> {
        self.get(k)?.parse().map_err(|_| "number_required")
    }
    fn route(&self) -> R<Route> {
        ensure(
            self.has("allow-live") && self.has("allow-spend") && self.has("allow-native"),
            "native_consent_required",
        )?;
        let route = Route {
            provider: self.get("provider")?.to_owned(),
            model: self.get("model")?.to_owned(),
            seconds: self.n("seconds")?,
            tokens: self.n("tokens")?,
            output: self.n("output")?,
            steps: self.n("steps")?,
        };
        route.validate()?;
        ensure(
            self.n("max-calls")? == route.steps,
            "call_limit_must_match_steps",
        )?;
        Ok(route)
    }
}
fn input(max: usize, limit: Limit) -> R<V> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut raw = vec![];
        if std::io::stdin()
            .take(max as u64 + 1)
            .read_to_end(&mut raw)
            .is_ok()
            && raw.len() <= max
        {
            let _ = tx.send(raw);
        }
    });
    let bytes = limit.receive(&rx)?;
    parse(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
}
fn research(kind: &str, args: &[String]) -> R<V> {
    let a = Args::parse(
        args,
        "allow-live allow-search allow-spend dry-run",
        "max-search-calls",
    )?;
    let endpoint = Endpoint::search(kind)?;
    let dry = a.has("dry-run");
    ensure(
        if dry {
            a.0.len() == 1
        } else {
            a.has("allow-live")
                && a.has("allow-spend")
                && a.has("allow-search")
                && a.get("max-search-calls")? == "1"
        },
        "search_consent_required",
    )?;
    let limit = Limit::seconds(20);
    let body = parallel::body(kind, &input(8192, limit)?)?;
    if dry {
        return Ok(json!({"endpoint":endpoint.url(),"request":body,"calls":0}));
    }
    let raw = network::post(endpoint, body.clone(), limit.shorter(16))?;
    parallel::results(kind, &body, &raw)
}
fn request(payload: V, share: bool) -> R<(V, Option<V>)> {
    if share {
        safety::exact(&payload, "packet references")?;
        safety::packet(&payload["packet"])?;
        Ok((
            payload["packet"].clone(),
            Some(parallel::reviewed(&payload["references"])?),
        ))
    } else {
        safety::packet(&payload)?;
        Ok((payload, None))
    }
}
const NATIVE_FLAGS: &str = "events allow-native allow-live allow-spend share-references";
const NATIVE_VALUES: &str =
    "image worker-sha256 provider model seconds tokens output steps max-calls";
fn execute(kind: &str, args: &[String], feed: &mut Option<Feed>) -> R<V> {
    let demo = kind == "demo";
    let a = match kind {
        "probe" => Args::parse(args, "", "image worker-sha256")?,
        "demo" => Args::parse(args, "events", "image worker-sha256 grader")?,
        "run" => Args::parse(args, NATIVE_FLAGS, NATIVE_VALUES)?,
        _ => return Err("unknown_operation"),
    };
    let image = a.get("image")?;
    let worker = a.get("worker-sha256")?;
    docker::pin(image)?;
    if kind == "probe" {
        let l = Limit::seconds(35);
        let mut probe = docker::Session::open(image, worker, l)?.probe(l)?;
        probe["image"] = image.into();
        return Ok(probe);
    }
    let route = if demo {
        Route::fixture(6, "fixture")
    } else {
        a.route()?
    };
    let limit = Limit::seconds(route.seconds);
    let (packet, refs) = if demo {
        let p = workshop::packet()?;
        safety::packet(&p)?;
        workshop::probe(a.get("grader")?, limit)?;
        (p, None)
    } else {
        request(
            input(1200000, limit.shorter(20))?,
            a.has("share-references"),
        )?
    };
    let events = feed.insert(Feed::new(
        route.profile(),
        route.steps,
        demo,
        a.has("events"),
    )?);
    events.stage("build")?;
    let mut broker = Broker::new(&route, &packet, refs.as_ref())?;
    let init = broker.init()?;
    let config = safety::digest(&init["config"]);
    let session = docker::Session::open(image, worker, limit)?;
    let info = session.info.clone();
    let updated = session.exchange(init, limit, |v| {
        broker.handle(v, events, |request, cap, turn| {
            if demo {
                return workshop::answer(&packet, turn);
            }
            let endpoint = Endpoint::model(&route.provider)?;
            network::post(
                endpoint,
                endpoint.completion(&route.model, request, cap)?,
                limit,
            )
        })
    })?;
    limit.left()?;
    let mut proof = broker.finish()?;
    let (reply, diff) = safety::reply(&packet, &updated)?;
    proof["worker"] = worker.into();
    proof["image"] = image.into();
    proof["cli"] = info["version"].clone();
    proof["cli_sha256"] = info["cli_sha256"].clone();
    proof["cgroup"] = info["cgroup"].clone();
    proof["config_sha256"] = config.into();
    proof["output_sha256"] = safety::digest(&reply).into();
    proof["exchange_sha256"] = safety::digest(&packet).into();
    if !demo {
        proof["endpoint"] = Endpoint::model(&route.provider)?.url().into();
    }
    if let Some(r) = refs {
        proof["references_sha256"] = safety::digest(&r).into();
        proof["reference_count"] = arr(&r)?.len().into();
    }
    let grade = if demo {
        events.stage("checking")?;
        let observed = workshop::grade(a.get("grader")?, &updated, Limit::seconds(80))?;
        events.verdict(
            observed["checks"].clone(),
            observed["passed"] == true,
            &diff,
        )?;
        observed
    } else {
        V::Null
    };
    events.stage("complete")?;
    Ok(
        json!({"schema":"kryzz.native-result/v1","kind":kind,"feed":events.at(0),"proof":proof,
 "reply":reply,"diff":diff,"diff_sha256":hash(&diff),"grade":grade,
 "status":if demo{"offline_fixture"}else{"requires_independent_check"},"approved":false}),
    )
}
fn dispatch(args: &[String], feed: &mut Option<Feed>) -> R<V> {
    let op = args.first().ok_or("explicit_operation_required")?.as_str();
    match op {
        "catalog" if args.len() == 1 => Ok(network::catalog()),
        "replay" => replay::run(Args::parse(&args[1..], "events", "")?.has("events")),
        "research" if args.len() >= 2 => research(&args[1], &args[2..]),
        "run" | "demo" | "probe" => execute(op, &args[1..], feed),
        _ => Err("unknown_operation"),
    }
}
fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|_| {}));
    let args = std::env::args_os()
        .skip(1)
        .map(|v| v.into_string().unwrap_or_default())
        .collect::<Vec<_>>();
    if args == ["--help"] {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args == ["--version"] {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let mut feed = None;
    let result = limit::install()
        .and_then(|_| dispatch(&args, &mut feed))
        .and_then(|row| {
            ensure(row.to_string().len() < LIMIT, "output_too_large")?;
            Ok(row)
        });
    let (row, code) = match result {
        Ok(v) => {
            let code = if v["grade"]["passed"] == false { 1 } else { 0 };
            (v, code)
        }
        Err(reason) => {
            if let Some(f) = feed.as_mut() {
                let _ = f.stage("blocked");
            }
            (
                json!({"schema":"kryzz.error/v1","error":reason,"feed":feed.map(|f|f.at(0))}),
                if reason == "cancelled" { 130 } else { 2 },
            )
        }
    };
    if send(&row).is_err() {
        return ExitCode::from(2);
    }
    ExitCode::from(code)
}

#[cfg(test)]
mod tests;
