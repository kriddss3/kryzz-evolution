//! The real Docker tests require an explicitly selected trusted local image.
//! Run with KRYZZ_TEST_IMAGE set and --ignored --test-threads=1.
use anyhow::Result;
use kryzz_core::{
    container::{bind, grade, probe, runtime},
    parse, Project,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    time::{Duration, Instant},
};

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(180)
}

#[test]
fn unpinned_expired_and_stopped_jobs_fail_closed() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut p = Project::open(temp.path(), "blocked")?;
    assert!(runtime(&p).is_err());
    assert!(grade(&p, &json!({}), &BTreeMap::new(), deadline()).is_err());
    for bad in [
        "--help",
        "node:24 --mount",
        "node:24\n",
        "../../image",
        "node;run",
        "NODE:24",
    ] {
        assert!(bind(&mut p, bad).is_err());
    }
    let digest = format!("sha256:{}", "a".repeat(64));
    assert!(probe(&digest, Instant::now()).is_err());
    p.set_stop(true)?;
    assert!(bind(&mut p, "node:24").is_err());
    assert!(p.fresh());
    Ok(())
}

#[test]
fn stale_worker_and_malformed_receipt_cannot_authorize_a_call() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut p = Project::open(temp.path(), "stale")?;
    let id = format!("sha256:{}", "0".repeat(64));
    p.data["app_runtime"] = json!({"image":id,"worker":"old","proof":{}});
    assert!(runtime(&p).is_err());
    p.data["app_runtime"]["worker"] = json!(kryzz_core::sha(include_bytes!(
        "../src/container_worker.js"
    )));
    assert!(runtime(&p).is_err());
    Ok(())
}

fn read_fixture(file: &str) -> Result<Value> {
    let dir = Path::new(file!())
        .parent()
        .unwrap()
        .join("fixtures/workshop");
    parse(&fs::read(dir.join(file))?)
}

fn studio() -> Result<(tempfile::TempDir, Project)> {
    let dir = tempfile::tempdir()?;
    let mut p = Project::open(dir.path(), "studio")?;
    let tag = std::env::var("KRYZZ_TEST_IMAGE")?;
    let pin = bind(&mut p, &tag)?;
    let p = Project::open(dir.path(), "studio")?;
    assert_eq!(pin["image"], runtime(&p)?);
    assert_eq!(pin["proof"]["uid"], 65534);
    assert_eq!(pin["proof"]["seccomp"], true);
    Ok((dir, p))
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted local Docker daemon"]
fn docker_workshop_matches_v03_per_check_results() -> Result<()> {
    let (_dir, mut p) = studio()?;
    let image = runtime(&p)?;
    assert_eq!(probe(&image, deadline())?, p.data["app_runtime"]["proof"]);
    assert_eq!(bind(&mut p, &image)?, p.data["app_runtime"]);
    assert_eq!(p.data["audit"].as_array().unwrap().len(), 1);
    let owner = read_fixture("owner.json")?;
    let dir = Path::new(file!())
        .parent()
        .unwrap()
        .join("fixtures/workshop/source");
    for (variant, ok) in [("broken.json", false), ("fixed.json", true)] {
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            files.insert(
                entry.file_name().into_string().unwrap(),
                fs::read_to_string(entry.path())?,
            );
        }
        for change in read_fixture(variant)?.as_array().unwrap() {
            files.insert(
                change["path"].as_str().unwrap().to_string(),
                change["content"].as_str().unwrap().to_string(),
            );
        }
        let result = grade(&p, &owner, &files, deadline())?;
        assert_eq!(result["runtime"], image);
        assert_eq!(result["worker"], p.data["app_runtime"]["worker"]);
        assert_eq!(result["passed"], ok);
        assert_eq!(
            result["checks"],
            json!({"build":true,"existing":true,"capacity":ok,"empty":true,"fraction":true,"total":ok,"announce":true,"event":true})
        );
    }
    Ok(())
}

fn isolate(p: &Project, source: &str) -> Result<Value> {
    let manifest = json!({
    "schema":"kryzz.app/v2","id":"isolation","split":"work","goal":"Check the export.",
    "steps":["Report available globals."],"tags":["isolation"],
    "files":["a.js"],"editable":["a.js"],"build":"esm-link",
    "checks":[
        {"id":"globals","kind":"call","file":"a.js","name":"types","args":[],
        "expect":["undefined","undefined","undefined"],"protected":true,"signal":"state"},
        {"id":"literal","kind":"absent","file":"a.js","text":"unrelated","protected":false,"signal":"render"}
    ]});
    grade(
        p,
        &manifest,
        &BTreeMap::from([("a.js".into(), source.into())]),
        deadline(),
    )
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted local Docker daemon"]
fn docker_rejects_out_of_graph_imports_and_excludes_host_globals() -> Result<()> {
    let (_dir, p) = studio()?;
    let blocked = isolate(&p, "import fs from 'node:fs';\n")?;
    assert_eq!(
        blocked["checks"],
        json!({"build":false,"globals":false,"literal":true})
    );
    let result = isolate(
        &p,
        "export function types(){return [typeof process,typeof require,typeof fetch]}\n",
    )?;
    assert_eq!(result["passed"], true);
    Ok(())
}

#[test]
#[ignore = "requires KRYZZ_TEST_IMAGE and a trusted local Docker daemon"]
fn docker_aborts_instead_of_scoring_truncated_output() -> Result<()> {
    let (_dir, p) = studio()?;
    let overflow = isolate(&p, "export function types(){return 'x'.repeat(66000)}\n");
    assert!(overflow.is_err());
    Ok(())
}
