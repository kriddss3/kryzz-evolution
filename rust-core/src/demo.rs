//! The only self-approval in the CLI is confined to a fresh synthetic demo.
//! The restart invokes this same trusted binary with fixed arguments.
use anyhow::{ensure, Context, Result};
use kryzz_core::{
    gate, learning, parse, read,
    suite::Suite,
    work::{run, Budget, Output},
    write_new, Project,
};
use serde_json::{json, Value};
use std::{
    env,
    path::Path,
    process::{Command, Stdio},
};

fn summaries(p: &Value) -> Result<Value> {
    let mut out = json!({});
    for (split, report) in p["evidence"].as_object().context("Missing comparison.")? {
        out[split] = report["summary"].clone()
    }
    Ok(out)
}
fn id(row: &Value) -> Result<&str> {
    row["id"].as_str().context("Missing id.")
}

pub fn demo(home: &Path, name: &str) -> Result<Value> {
    let mut p = Project::open(home, name)?;
    ensure!(p.fresh(), "Use a fresh project for demo.");
    p.check()?;
    let suite = p.root.join("fixture.json");
    write_new(&suite, include_bytes!("../examples/labels.json"))?;
    Suite::register(&mut p, &suite, true)?;
    p.remember("Use separators from the public label specification.")?;
    let fixture = || Budget::offline("fixture", 14);
    let first = p.root.join("first.diff");
    let before = run(
        &mut p,
        &suite,
        "page",
        &mut fixture()?,
        Output {
            out: Some(&first),
            ..Output::default()
        },
        None,
    )?;
    ensure!(before["passed"] == false, "Unexpected baseline.");
    let good = learning::review(&mut p, id(&before)?, None, None, None, None)?;
    let bad = learning::review(&mut p, id(&before)?, None, None, Some("compact"), None)?;
    let rejected = gate::compare(&mut p, &suite, id(&bad)?, &mut fixture()?, false)?;
    ensure!(
        rejected["state"] == "rejected" && rejected["evidence"].get("holdout").is_none(),
        "Unexpected validation result."
    );
    let qualified = gate::compare(&mut p, &suite, id(&good)?, &mut fixture()?, false)?;
    ensure!(qualified["state"] == "eligible", "Unexpected final result.");
    let promoted = learning::approve(&mut p, id(&good)?)?;
    let retry = p.root.join("retry.diff");
    #[cfg(target_os = "linux")]
    let exe = Path::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let exe = env::current_exe()?;
    let mut command = Command::new(exe);
    command
        .env_clear()
        .stdin(Stdio::null())
        .arg("--home")
        .arg(home)
        .args(["-p", name, "--json", "run"])
        .arg(&suite)
        .args(["page", "--backend", "fixture", "--out"])
        .arg(&retry);
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(v) = env::var_os(key) {
            command.env(key, v);
        }
    }
    let result = command.output()?;
    ensure!(result.status.success(), "Fresh native retry failed.");
    let after = parse(&result.stdout)?;
    let mut reopened = Project::open(home, name)?;
    ensure!(
        after["passed"] == true
            && after["used"] == json!(["word-joins@1"])
            && id(&after)? != id(&before)?
            && reopened.data["runs"][id(&after)?] == after,
        "Restart did not prove skill reuse."
    );
    let kiosk = p.root.join("kiosk.json");
    write_new(&kiosk, include_bytes!("../examples/kiosk.json"))?;
    Suite::register(&mut reopened, &kiosk, true)?;
    let followup = run(
        &mut reopened,
        &kiosk,
        "kiosk",
        &mut Budget::offline("fixture", 1)?,
        Output {
            out: Some(&p.root.join("kiosk.diff")),
            ..Output::default()
        },
        None,
    )?;
    ensure!(
        followup["passed"] == true && followup["used"] == after["used"],
        "Transfer task failed."
    );
    Ok(
        json!({"followup":followup,"mode":"OFFLINE FIXTURE","project":name,"state_dir":p.root,"suite":suite,"first":before,
        "proposed_diff":good["diff"],"bad":{"proposal":bad["id"],"state":rejected["state"],"scores":summaries(&rejected)?},
        "promotion":promoted,"comparison":summaries(&qualified)?,"fresh_process":after,
        "patch":String::from_utf8(read(&retry,32_000)?)?,"model_calls":0,"cost_usd":0}),
    )
}
