//! Independent native regression tests ported from the public v0.3 fixtures.
use kryzz_core::{
    digest, dump,
    gate::{compare, pair_stats},
    learning::{approve, review, rollback},
    parse,
    suite::Suite,
    work::{retrieve, run, Budget, Output},
    Project,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn data() -> Value {
    parse(include_bytes!("../examples/labels.json")).unwrap()
}
fn suite(d: &TempDir, v: &Value) -> PathBuf {
    let path = d.path().join("tasks.json");
    fs::write(&path, serde_json::to_vec(v).unwrap()).unwrap();
    path
}
fn fixture() -> Budget {
    Budget::offline("fixture", 14).unwrap()
}
fn prepare(v: &Value) -> (TempDir, Project, PathBuf, String) {
    let d = tempfile::tempdir().unwrap();
    let path = suite(&d, v);
    let mut p = Project::open(d.path(), "test").unwrap();
    Suite::register(&mut p, &path, true).unwrap();
    let r = run(
        &mut p,
        &path,
        "page",
        &mut fixture(),
        Output::default(),
        None,
    )
    .unwrap();
    assert_eq!(r["passed"], false);
    assert_eq!(r["observation"]["signals"], json!(["whitespace-runs"]));
    let proposal = review(&mut p, r["id"].as_str().unwrap(), None, None, None, None).unwrap();
    let id = proposal["id"].as_str().unwrap().to_owned();
    (d, p, path, id)
}
fn compare_ok(p: &mut Project, path: &Path, id: &str) -> Value {
    let v = compare(p, path, id, &mut fixture(), false).unwrap();
    assert_eq!(v["state"], "eligible");
    assert_eq!(v["evidence"]["holdout"]["summary"]["new_pass"], 3);
    assert_eq!(v["evidence"]["holdout"]["summary"]["old_pass"], 1);
    v
}
fn alternate(p: &mut Project, id: &str, tactic: &str) -> String {
    let rid = p.data["proposals"][id]["candidate"]["provenance"]["run"]
        .as_str()
        .unwrap()
        .to_owned();
    review(p, &rid, None, None, Some(tactic), None).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn generation_never_sees_test_vectors_and_evidence_redacts_blind_cases() {
    let (_d, mut p, path, id) = prepare(&data());
    let doc = data();
    let (_, packet) =
        kryzz_core::work::request(&doc["tasks"][0], &json!({}), &json!([]), &fixture()).unwrap();
    let packet_data = parse(packet.split_once('\n').unwrap().1.as_bytes()).unwrap();
    for marker in ["group", "protected", "checks", "split", "expect"] {
        assert!(packet_data.get(marker).is_none());
    }
    assert!(!packet.contains("Warm") && !packet.contains("West Gate"));
    let row = compare_ok(&mut p, &path, &id);
    assert!(p.active().unwrap().as_object().unwrap().is_empty());
    for marker in [
        "Warm",
        "page_key",
        "Lake",
        "Oak",
        "Lobby",
        "channel_key",
        "route_key",
    ] {
        assert!(!dump(&p.data).contains(marker), "{marker}");
    }
    for split in ["train", "validation", "holdout"] {
        for (i, v) in row["evidence"][split]["pairs"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            assert_eq!(v["config_sha256"], digest(&row["config"]));
            assert_eq!(v["old"]["source_sha256"], v["new"]["source_sha256"]);
            assert_eq!(v["order"][0], if i % 2 == 0 { "old" } else { "new" });
            assert_eq!(v["new"]["metrics"]["cost_usd"], 0);
            if split == "holdout" {
                assert_eq!(v["task"], format!("blind-{}", i + 1))
            }
        }
    }
}

#[test]
fn harmful_change_and_tie_both_leave_final_sealed() {
    let (_d, mut p, path, id) = prepare(&data());
    for tactic in ["compact", "inclusive"] {
        let other = alternate(&mut p, &id, tactic);
        let v = compare(&mut p, &path, &other, &mut fixture(), false).unwrap();
        assert_eq!(v["state"], "rejected");
        if tactic == "compact" {
            let s = &v["evidence"]["validation"]["summary"];
            assert_eq!(s["regressions"], json!(["level"]));
            assert_eq!(s["protected_failures"], json!(["level"]));
        }
        assert!(v["evidence"].get("holdout").is_none());
        assert!(approve(&mut p, &other).is_err());
        assert_eq!(p.data["spent"], json!([]));
        assert_eq!(p.data["suites"]["label-fixture"]["holdout"], "sealed");
    }
}
#[test]
fn single_lost_check_vetoes_even_a_net_gain() {
    let won = json!({"task":"won","protected":false,"old":{"checks":[false],"passed":false},"new":{"checks":[true],"passed":true}});
    let mixed = json!({"task":"mixed","protected":false,"old":{"checks":[true,false],"passed":false},"new":{"checks":[false,false],"passed":false}});
    let s = pair_stats(&[won, mixed]).unwrap();
    assert_eq!(s["new_pass"], 1);
    assert_eq!(s["old_pass"], 0);
    assert_eq!(s["improved"], false);
    assert_eq!(s["lost_checks"], json!([["mixed", 0]]));
}
#[test]
fn malformed_pairs_fail_closed() {
    let pair = json!({"task":"same","protected":false,"old":{"checks":[true],"passed":true},"new":{"checks":[true],"passed":true}});
    for checks in [
        json!([]),
        json!([true, true]),
        json!([null]),
        json!([1]),
        json!([false]),
    ] {
        let mut v = pair.clone();
        v["new"]["checks"] = checks;
        assert!(pair_stats(&[v]).is_err());
    }
}
#[test]
fn holdout_regression_vetoes_validation_winner_and_spends_final() {
    let mut v = data();
    v["tasks"][5]["checks"][0] = json!({"args":["Two  Chairs"],"expect":"two__chairs"});
    let (d, mut p, path, id) = prepare(&v);
    let r = compare(&mut p, &path, &id, &mut fixture(), false).unwrap();
    assert_eq!(r["evidence"]["validation"]["summary"]["improved"], true);
    assert_eq!(r["reason"], "holdout gate");
    assert!(approve(&mut p, &id).is_err());
    let q = Project::open(d.path(), "test").unwrap();
    assert_eq!(q.data["suites"]["label-fixture"]["holdout"], "spent");
}
#[test]
fn failure_inside_a_final_arm_burns_holdout_before_scoring() {
    let mut v = data();
    // Valid shape, but fixture needs a lower() operation on every task.
    v["tasks"][4]["source"] = json!("def route_key(text):\n    return text\n");
    let (d, mut p, path, id) = prepare(&v);
    assert!(compare(&mut p, &path, &id, &mut fixture(), false).is_err());
    let mut q = Project::open(d.path(), "test").unwrap();
    assert_eq!(q.data["suites"]["label-fixture"]["holdout"], "spent");
    assert_eq!(q.data["proposals"][&id]["state"], "evaluating");
    assert!(q.data["proposals"][&id]["evidence"]
        .get("holdout")
        .is_none());
    assert!(approve(&mut q, &id).is_err());
    kryzz_core::learning::reject(&mut q, &id).unwrap();
}
#[test]
fn repackaged_inputs_do_not_renew_holdout() {
    let (d, mut p, path, id) = prepare(&data());
    compare_ok(&mut p, &path, &id);
    let mut renamed = data();
    renamed["id"] = json!("new-name");
    suite(&d, &renamed);
    Suite::register(&mut p, &path, true).unwrap();
    let r = run(
        &mut p,
        &path,
        "page",
        &mut fixture(),
        Output::default(),
        None,
    )
    .unwrap();
    let row = review(&mut p, r["id"].as_str().unwrap(), None, None, None, None).unwrap();
    let err = compare(
        &mut p,
        &path,
        row["id"].as_str().unwrap(),
        &mut fixture(),
        false,
    )
    .unwrap_err();
    assert!(err.to_string().contains("already consumed"));
}
#[test]
fn approval_rechecks_candidate_evidence_and_pair_shape() {
    let (_d, mut p, path, id) = prepare(&data());
    let original = p.data.clone();
    p.data["proposals"][&id]["candidate"]["body"] = json!("Different advice.");
    assert!(compare(&mut p, &path, &id, &mut fixture(), false).is_err());
    p.data = original;
    compare_ok(&mut p, &path, &id);
    let eligible = p.data.clone();
    for field in [
        "summary",
        "truncation",
        "config",
        "source",
        "order",
        "attribution",
    ] {
        p.data = eligible.clone();
        let v = &mut p.data["proposals"][&id];
        let pairs = &mut v["evidence"]["holdout"]["pairs"];
        match field {
            "summary" => v["evidence"]["holdout"]["summary"]["new_pass"] = json!(500),
            "truncation" => {
                pairs.as_array_mut().unwrap().pop();
            }
            "config" => pairs[0]["config_sha256"] = json!("changed"),
            "source" => pairs[0]["new"]["source_sha256"] = json!("changed"),
            "order" => pairs[0]["order"] = json!(["new", "new"]),
            "attribution" => pairs[0]["new"]["used"] = json!([]),
            _ => unreachable!(),
        }
        assert!(approve(&mut p, &id).is_err());
        // A recomputed digest alone must not make inconsistent pairs approvable.
        let v = &mut p.data["proposals"][&id];
        v["evidence_hash"] = json!(digest(&json!([
            v["evidence"],
            v["config"],
            v["trusted_sha256"]
        ])));
        assert!(approve(&mut p, &id).is_err(), "{field}");
    }
}
#[test]
fn pilot_is_single_use_and_cannot_promote() {
    let (_d, mut p, path, id) = prepare(&data());
    let pilot = compare(&mut p, &path, &id, &mut fixture(), true).unwrap();
    assert_eq!(pilot["state"], "pilot-only");
    assert_eq!(p.data["spent"], json!([]));
    assert!(approve(&mut p, &id).is_err());
    assert!(compare(&mut p, &path, &id, &mut fixture(), true).is_err());
    compare_ok(&mut p, &path, &id);
}
#[test]
fn stale_context_blocks_evaluation_and_approval() {
    for evaluate in [false, true] {
        let (_d, mut p, path, id) = prepare(&data());
        if evaluate {
            compare_ok(&mut p, &path, &id);
        }
        p.remember("Paths use forward slashes.").unwrap();
        assert!(compare(&mut p, &path, &id, &mut fixture(), false).is_err());
        assert!(approve(&mut p, &id).is_err());
    }
}
#[test]
fn paired_work_requires_sufficient_context_and_calls_before_any_arm() {
    let (_d, mut p, path, id) = prepare(&data());
    for mut b in [
        Budget::offline("fixture", 13).unwrap(),
        Budget::new("fixture", 14, 1, 1, 0).unwrap(),
    ] {
        let prior = p.data.clone();
        assert!(compare(&mut p, &path, &id, &mut b, false).is_err());
        assert_eq!(p.data, prior);
    }
    for (calls, seconds, tokens, cap) in [
        (0, 1, 1, 0),
        (49, 1, 1, 0),
        (1, 0, 1, 0),
        (1, 1801, 1, 0),
        (1, 1, 0, 0),
        (1, 1, 500001, 0),
        (1, 1, 1, 2001),
    ] {
        assert!(Budget::new("repair", calls, seconds, tokens, cap).is_err());
    }
}
#[test]
fn unrelated_candidate_cannot_claim_a_win() {
    let mut v = data();
    for i in [4, 6] {
        v["tasks"][i]["tags"] = json!(["unrelated"])
    }
    let (_d, mut p, path, id) = prepare(&v);
    assert!(compare(&mut p, &path, &id, &mut fixture(), false).is_err());
    assert_eq!(p.data["proposals"][&id]["state"], "proposed");
}
#[test]
fn cross_split_leakage_rejected_for_each_fingerprint() {
    let d = tempfile::tempdir().unwrap();
    let mut p = Project::open(d.path(), "leaks").unwrap();
    for k in ["group", "id", "source", "goal", "checks"] {
        let mut v = data();
        v["tasks"][6][k] = v["tasks"][0][k].clone();
        assert!(
            Suite::register(&mut p, &suite(&d, &v), true).is_err(),
            "{k}"
        );
    }
    assert!(p.fresh());
    Suite::register(&mut p, &suite(&d, &data()), true).unwrap();
    let mut v = data();
    v["id"] = json!("other");
    v["tasks"][0]["split"] = json!("validation");
    assert!(Suite::register(&mut p, &suite(&d, &v), true).is_err());
}
#[test]
fn exact_byte_pin_and_checker_pin_block_drift() {
    let (d, mut p, path, _) = prepare(&data());
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(b' ');
    fs::write(&path, bytes).unwrap();
    assert!(Suite::register(&mut p, &path, false).is_err());
    suite(&d, &data());
    p.data["suites"]["label-fixture"]["engine"] = json!("other");
    assert!(Suite::register(&mut p, &path, false).is_err());
}
#[test]
fn ranked_retrieval_charges_the_complete_ascii_escaped_array() {
    let entry =
        |k: &str, t: Value| json!({"key":k,"tags":t,"body":"Café","tactic":"advice","version":2});
    let pool = json!({"a":entry("a",json!(["text"])),"b":entry("b",json!(["text","label"])),"c":entry("c",json!(["texture"]))});
    let winner = vec![pool["b"].clone()];
    let encoded = dump(&winner);
    assert!(encoded.contains("Caf\\u00e9"));
    assert_eq!(
        retrieve(&pool, &json!(["text", "label"]), encoded.len()).unwrap(),
        winner
    );
    assert!(retrieve(&pool, &json!(["text"]), 0).unwrap().is_empty());
    assert!(retrieve(&pool, &json!(["tex"]), 2000).unwrap().is_empty());
}
#[test]
fn protected_validation_must_survive_a_new_suite() {
    let (d, mut p, path, id) = prepare(&data());
    compare_ok(&mut p, &path, &id);
    approve(&mut p, &id).unwrap();
    let mut revised = data();
    revised["id"] = json!("revised");
    revised["tasks"][2]["checks"][1]["args"] = json!(["tweaked"]);
    for t in revised["tasks"].as_array_mut().unwrap().iter_mut().skip(4) {
        for check in t["checks"].as_array_mut().unwrap() {
            check["args"][0] = json!(format!("{} new", check["args"][0].as_str().unwrap()));
        }
    }
    suite(&d, &revised);
    Suite::register(&mut p, &path, true).unwrap();
    let r = run(
        &mut p,
        &path,
        "page",
        &mut fixture(),
        Output::default(),
        None,
    )
    .unwrap();
    let pr = review(
        &mut p,
        r["id"].as_str().unwrap(),
        None,
        None,
        Some("inclusive"),
        None,
    )
    .unwrap();
    let err = compare(
        &mut p,
        &path,
        pr["id"].as_str().unwrap(),
        &mut fixture(),
        false,
    )
    .unwrap_err();
    assert!(err.to_string().contains("Carry forward"));
    assert_eq!(p.data["suites"]["revised"]["holdout"], "sealed");
}
#[test]
fn next_version_retains_history_and_restores_prior_behavior() {
    let mut v = data();
    v["tasks"][2]["checks"][1]["args"] = json!(["Tower"]);
    let (d, mut p, path, id) = prepare(&v);
    compare_ok(&mut p, &path, &id);
    approve(&mut p, &id).unwrap();
    v["id"] = json!("threshold-next");
    for (i, t) in v["tasks"].as_array_mut().unwrap().iter_mut().enumerate() {
        if i == 2 {
            continue;
        }
        let op = if t["protected"] == true { ">=" } else { ">" };
        t["goal"] = json!(format!("Return boolean for inclusive gate {i}."));
        t["source"] = json!(format!(
            "def meets_{i}(got, limit):\n    return got {op} limit\n"
        ));
        t["checks"] =
            json!([{"args":[i+110,i+110],"expect":true},{"args":[i+110,i+300],"expect":false}]);
    }
    suite(&d, &v);
    Suite::register(&mut p, &path, true).unwrap();
    let repair = || Budget::offline("repair", 14).unwrap();
    let do_run =
        |p: &mut Project| run(p, &path, "page", &mut repair(), Output::default(), None).unwrap();
    let r = do_run(&mut p);
    let next = review(&mut p, r["id"].as_str().unwrap(), None, None, None, None).unwrap();
    assert_eq!(next["candidate"]["version"], 2);
    assert!(next["diff"]
        .as_str()
        .unwrap()
        .contains("-tactic = \"whitespace\""));
    let id = next["id"].as_str().unwrap();
    compare(&mut p, &path, id, &mut repair(), false).unwrap();
    approve(&mut p, id).unwrap();
    assert_eq!(do_run(&mut p)["passed"], true);
    rollback(&mut p, "word-joins", None).unwrap();
    let mut p = Project::open(d.path(), "test").unwrap();
    let row = do_run(&mut p);
    assert_eq!(row["used"], json!(["word-joins@1"]));
    assert_eq!(row["passed"], false);
    assert_eq!(
        p.data["versions"]["word-joins"].as_array().unwrap().len(),
        2
    );
}
