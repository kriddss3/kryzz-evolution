//! Built-in deterministic workshop. Only the host contains the oracle or synthetic answers.
use crate::{docker, limit::Limit, safety, wire::*};
use serde_json::json;
const OWNER: &[u8] = include_bytes!("../fixtures/workshop/owner.json");
const FIXED: &[u8] = include_bytes!("../fixtures/workshop/fixed.json");
const JS: &str = include_str!("../fixtures/observe.cjs");
pub fn packet() -> R<V> {
    let m = parse(OWNER)?;
    let files = json!({
  "count.js":include_str!("../fixtures/workshop/source/count.js"),
  "view.js":include_str!("../fixtures/workshop/source/view.js"),
  "index.html":include_str!("../fixtures/workshop/source/index.html"),
  "style.css":include_str!("../fixtures/workshop/source/style.css"),
  "ui.js":include_str!("../fixtures/workshop/source/ui.js")});
    let fixture = parse(FIXED)?;
    let mut answers = json!({});
    for row in arr(&fixture)? {
        answers[txt(&row["path"])?] = row["content"].clone();
    }
    ensure(
        safety::digest(&json!([m, files, answers]))
            == "9315241d05b54513f5f2bf6a20d593f477cdc8116a45e601315c2846c54df6c4",
        "workshop_pin_changed",
    )?;
    Ok(
        json!({"schema":"kryzz.exchange/v2","ticket":format!("job-{:010x}",0),"task":{"goal":m["goal"],"steps":m["steps"],"tags":m["tags"],"editable":m["editable"]},"source":files,"advice":[],"project_notes":[]}),
    )
}
pub fn answer(packet: &V, turn: u64) -> R<V> {
    let fixed = parse(FIXED)?;
    let action = match turn {
        1 => Some(("shell", json!({"command":"wc -l count.js"}))),
        2 => Some(("read", json!({"path":"count.js"}))),
        3 => Some((
            "edit",
            json!({"path":"count.js","oldString":packet["source"]["count.js"],"newString":fixed[0]["content"]}),
        )),
        4 | 5 => Some(("write", fixed[turn as usize - 3].clone())),
        6 => None,
        _ => return Err("fixture_exhausted"),
    };
    let choice = if let Some((name, args)) = action {
        json!({"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"type":"function","id":format!("fixture_{turn}"),"function":{"name":name,"arguments":safety::ascii(&args)}}]}})
    } else {
        json!({"finish_reason":"stop","message":{"role":"assistant","content":"Handwritten workshop edits complete."}})
    };
    Ok(
        json!({"model":"fixture","choices":[choice],"usage":{"prompt_tokens":100,"completion_tokens":20}}),
    )
}
fn observe(pin: &str, request: V, limit: Limit) -> R<V> {
    docker::pin(pin)?;
    let id = docker::name()?;
    let mut args = docker::base(&id);
    args.extend(
        [
            "--ulimit=cpu=4:4",
            "--ulimit=nproc=16:16",
            "--ulimit=nofile=64:64",
            "--ulimit=fsize=0:0",
            "--workdir=/",
            "--entrypoint=/usr/bin/prlimit",
            pin,
            "--as=805306368:805306368",
            "--",
            "/usr/local/bin/node",
            "--jitless",
            "--max-old-space-size=48",
            "--v8-pool-size=1",
            "--no-addons",
            "--permission",
            "--allow-fs-read=/proc/self/limits",
            "--allow-fs-read=/proc/self/status",
            "--experimental-vm-modules",
            "--no-warnings",
            "-e",
            JS,
        ]
        .map(String::from),
    );
    docker::once(
        args,
        Some(id),
        request.to_string().into_bytes(),
        65536,
        limit.shorter(10),
    )
}
pub fn probe(pin: &str, limit: Limit) -> R<V> {
    let reply = observe(pin, json!({"op":"probe"}), limit)?;
    ensure(
        reply["uid"] == 65534
            && reply["seccomp"] == true
            && txt(&reply["version"])?.starts_with("v24.")
            && reply["limits"]
                == json!({"Max cpu time":4,"Max open files":64,"Max processes":16,"Max address space":805306368,"Max file size":0,"Max core file size":0}),
        "verifier_unavailable",
    )?;
    Ok(reply)
}
pub fn grade(pin: &str, files: &V, limit: Limit) -> R<V> {
    let manifest = parse(OWNER)?;
    let mut modules = json!({});
    for (name, value) in obj(files)? {
        if name.ends_with(".js") {
            modules[name] = value.clone();
        }
    }
    let linked = observe(pin, json!({"op":"link","files":modules}), limit)?;
    ensure(
        linked == json!({"value":true}) || linked == json!({"failed":true}),
        "bad_build_evidence",
    )?;
    let built = linked["value"] == true;
    let mut checks = json!({"build":built});
    for check in arr(&manifest["checks"])? {
        let f = txt(&check["file"])?;
        let pass = match txt(&check["kind"])? {
            "call" if built => {
                let result = observe(
                    pin,
                    json!({"op":"call","file":f,"files":modules,"name":check["name"],"args":check["args"]}),
                    limit,
                )?;
                ensure(
                    result == json!({"failed":true})
                        || obj(&result)?.len() == 1 && result.get("value").is_some(),
                    "bad_verifier_evidence",
                )?;
                result.get("value") == Some(&check["expect"])
            }
            "call" => false,
            "contains" => txt(&files[f])?.contains(txt(&check["text"])?),
            _ => return Err("unknown_check"),
        };
        checks[txt(&check["id"])?] = pass.into();
    }
    ensure(obj(&checks)?.len() == 8, "missing_workshop_checks")?;
    Ok(
        json!({"runtime":pin,"worker":hash(JS),"manifest":safety::digest(&manifest),"checks":checks,"passed":obj(&checks)?.values().all(|v|v==true)}),
    )
}
