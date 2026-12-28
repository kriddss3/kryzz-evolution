//! Synthetic v0.3 evaluator vectors. The expected rows below are fixed before
//! generation and include individual failed checks, not just aggregate scores.
use kryzz_core::evaluator::{
    check, excerpt, generate, normalized, observation, patch, patch_against, signature,
};
use serde_json::{json, Value};

const LABELS: &str = include_str!("../examples/labels.json");
const LIMITS: &str = include_str!("../examples/limits.json");
const PILOT: &str = include_str!("../examples/pilot.json");
const RETRY: &str = include_str!("fixtures/retry.json");

fn tasks(suite: &str) -> Vec<Value> {
    let mut suite: Value = serde_json::from_str(suite).unwrap();
    serde_json::from_value(suite["tasks"].take()).unwrap()
}

#[test]
fn full_label_fixture_and_harmful_compact_vectors() {
    let baseline = [
        [true, false],
        [false, true],
        [true, true],
        [false, false],
        [false, false],
        [true, true],
        [false, false],
    ];
    let compact = [
        [false, false],
        [false, true],
        [false, true],
        [false, false],
        [false, false],
        [false, true],
        [false, false],
    ];
    for (i, task) in tasks(LABELS).iter().enumerate() {
        let source = task["source"].as_str().unwrap();
        let run = |tactics: &[&str]| {
            let code = generate("fixture", source, tactics).unwrap();
            check(task, &code).unwrap()
        };
        assert_eq!(run(&[]), baseline[i]);
        assert_eq!(run(&["compact"]), compact[i]);
        assert_eq!(run(&["whitespace"]), [true, true]);
        // A later tactic cannot replace a transformation already made.
        assert_eq!(run(&["compact", "whitespace"]), compact[i]);
        assert_eq!(run(&["whitespace", "compact"]), [true, true]);
    }
}

#[test]
fn label_rewrite_and_reviewer_are_byte_and_signal_compatible() {
    let task = &tasks(LABELS)[0];
    let source = task["source"].as_str().unwrap();
    let first = generate("fixture", source, &[]).unwrap();
    assert_eq!(
        first,
        "def page_key(text):\n    return text.strip().lower().replace(' ', '-')\n"
    );
    assert_eq!(
        observation(task, &first, &[true, false]).unwrap(),
        json!({
            "signals":["whitespace-runs"], "suggested":"whitespace", "basis":"failed-checks"
        })
    );
    let next = generate("fixture", source, &["whitespace"]).unwrap();
    assert_eq!(
        next,
        "def page_key(text):\n    return '-'.join(text.strip().lower().split())\n"
    );
    assert_eq!(
        observation(task, &next, &[true, true]).unwrap(),
        json!({
            "signals":["whitespace-runs"], "suggested":"whitespace", "basis":"verified-success"
        })
    );
    assert_eq!(
        patch(source, &next).unwrap(),
        concat!(
            "--- a/page_key.py\n+++ b/page_key.py\n@@ -2 +2 @@\n",
            "-    return text.lower().replace(' ', '-')\n",
            "+    return '-'.join(text.strip().lower().split())\n"
        )
    );
}

#[test]
fn all_threshold_and_pilot_tasks_include_exact_boundary() {
    for task in tasks(LIMITS).iter().chain(tasks(PILOT).iter()) {
        let source = task["source"].as_str().unwrap();
        assert_eq!(generate("repair", source, &[]).unwrap(), source);
        let mut expected = vec![true; task["checks"].as_array().unwrap().len()];
        expected[0] = task["protected"] == true;
        assert_eq!(check(task, source).unwrap(), expected);
        let inclusive = generate("repair", source, &["inclusive"]).unwrap();
        let passed = check(task, &inclusive).unwrap();
        assert!(passed.iter().all(|x| *x));
        assert_eq!(
            observation(task, &inclusive, &passed).unwrap()["suggested"],
            "inclusive"
        );
        let exclusive = generate("repair", &inclusive, &["exclusive"]).unwrap();
        expected[0] = false;
        assert_eq!(check(task, &exclusive).unwrap(), expected);
    }
}

#[test]
fn retry_uses_both_bounds_preserving_exclusions_and_rate_limit() {
    let suite = tasks(RETRY);
    let task = &suite[0];
    let source = task["source"].as_str().unwrap();
    let first = generate("repair", source, &[]).unwrap();
    assert_eq!(first, source);
    let passed = check(task, &first).unwrap();
    assert_eq!(
        passed,
        [true, true, false, true, true, true, false, true, false, true]
    );
    assert_eq!(
        observation(task, &first, &passed).unwrap(),
        json!({
            "signals":["equality"],"suggested":"inclusive","basis":"failed-checks"
        })
    );
    assert_eq!(patch(source, &first).unwrap(), "");
    let fixed = generate("repair", source, &["inclusive"]).unwrap();
    assert_eq!(
        patch(source, &fixed).unwrap(),
        concat!(
            "--- a/retry_policy.py\n+++ b/retry_policy.py\n@@ -13,2 +13,2 @@\n",
            "-    in_range = status > first_error\n-    within_limit = status < upper\n",
            "+    in_range = status >= first_error\n+    within_limit = status <= upper\n"
        )
    );
    for task in &suite {
        let candidate =
            generate("repair", task["source"].as_str().unwrap(), &["inclusive"]).unwrap();
        assert!(check(task, &candidate).unwrap().iter().all(|x| *x));
    }
    // Recompute from data including policy values absent from the example.
    let changed = fixed.replace("429", "431").replace("501, 505", "502, 508");
    let custom = json!({"source":source,"checks":[
        {"args":[431,100],"expect":true}, {"args":[429,599],"expect":false},
        {"args":[502,599],"expect":false}, {"args":[501,599],"expect":true}
    ]});
    assert_eq!(check(&custom, &changed).unwrap(), [true; 4]);
}

#[test]
fn only_selected_lines_in_patch_with_original_numbering() {
    let source = "def eligible(points, threshold):\n    return points > threshold\n";
    let module = format!("\"\"\"Sample module.\"\"\"\n\n\n{source}\n\ndef display_name(label):\n    return label.strip()\n");
    let fixed = generate("repair", source, &["inclusive"]).unwrap();
    assert_eq!(
        excerpt(&module.replace('\n', "\r\n"), "eligible").unwrap(),
        source
    );
    assert_eq!(
        patch_against(source, &fixed, &module, "limits.py").unwrap(),
        concat!(
            "--- a/limits.py\n+++ b/limits.py\n@@ -5 +5 @@\n",
            "-    return points > threshold\n+    return points >= threshold\n"
        )
    );
    assert!(patch_against(source, &fixed, &fixed, "limits.py").is_err());
    assert!(patch_against(source, &fixed, &module, "../other.py").is_err());
    for bad in [
        format!("{module}{source}"),
        format!("@decorator\n{source}"),
        format!("'''\n{source}'''\n"),
    ] {
        assert!(excerpt(&bad, "eligible").is_err());
    }
}

#[test]
fn manual_identity_preserves_json_types_and_checks_arity() {
    let source = "def value(x):\n    return x";
    let task = json!({"source":source,"checks":[
        {"args":[1],"expect":true}, {"args":[1.0],"expect":1}, {"args":[[1,true]],"expect":[1,true]},
        {"args":[-0.0],"expect":0.0}
    ]});
    assert_eq!(check(&task, source).unwrap(), [false, false, true, false]);
    assert!(check(&task, "def value(y):\n    return y").is_err());
    assert!(check(
        &json!({"source":source,"checks":[{"args":[],"expect":1}]}),
        source
    )
    .is_err());
    assert!(observation(&task, source, &[false]).is_err());
}

#[test]
fn bound_expanded_text_and_nested_input_values() {
    let source = "def key(x):\n    return x";
    let too_many_words =
        json!({"source":source,"checks":[{"args":["x ".repeat(257)],"expect":""}]});
    assert!(check(
        &too_many_words,
        "def key(x):\n    return '-'.join(x.split())"
    )
    .is_err());
    let large_array =
        json!({"source":source,"checks":[{"args":[vec!["á".repeat(500);3]],"expect":""}]});
    assert!(check(&large_array, source).is_err());
    let oversized = json!({"source":source,"checks":[{"args":[" ".repeat(1024)],"expect":"ok"}]});
    assert!(check(
        &oversized,
        "def key(x):\n    return x.replace(' ', 'abcdefgh')"
    )
    .is_err());
}

#[test]
fn bounded_numeric_guards_and_overflow() {
    let source = "def cap(x, y):\n    return x";
    let task =
        json!({"source":source,"checks":[{"args":[3,4],"expect":6},{"args":[-1,0],"expect":0}]});
    let candidate = "def cap(x, y):\n    if x < 0:\n        return 0\n    total = min(x, y)\n    return total * 2";
    assert_eq!(check(&task, candidate).unwrap(), [true, true]);
    let large = json!({"source":source,"checks":[{"args":[1_000_000_000_000_i64,1_000_000_000_000_i64],"expect":0}]});
    assert!(check(&large, "def cap(x, y):\n    return x * y").is_err());
}

#[test]
fn unicode_casefold_and_redacted_observation() {
    let source = "def key(x):\n    return x.lower()";
    let task = json!({"source":source,"checks":[{"args":["Straße"],"expect":"strasse"}]});
    let old = check(&task, source).unwrap();
    assert_eq!(old, [false]);
    assert_eq!(
        observation(&task, source, &old).unwrap(),
        json!({
            "signals":["unicode-case"],"basis":"failed-checks","suggested":"casefold"
        })
    );
    let new = generate("repair", source, &["casefold"]).unwrap();
    assert_eq!(check(&task, &new).unwrap(), [true]);
}

#[test]
fn normalize_formatting_before_split_comparison() {
    let a = "def compare(left, right):\n    return left >= right\n";
    let b = "def compare(left,right):\r\n    return left>=right\r\n";
    assert_eq!(normalized(a).unwrap(), normalized(b).unwrap());
    assert_ne!(
        normalized(a).unwrap(),
        normalized(&a.replace(">=", ">")).unwrap()
    );
}

#[test]
fn refuse_side_effects_malformed_shapes_and_excessive_work() {
    let task = &tasks(LABELS)[0];
    for payload in [
        "import os\n    return text",
        "return open('forbidden', 'w')",
        "return __import__('os')",
        "return text.__class__",
        "while True:\n        return text",
        "return 'x' * 100000000",
        "return 2**60000",
        "return f'{text}'",
        "return [v for v in text]",
        "return text.format()",
        "return text if True else open('x')",
        "return text\n    import os",
        "return text; print(text)",
        "return text.lower().replace(' ', call())",
        "return text # comment",
        "return text\n\ndef more(x):\n    return x",
        "if True:\n        return True\n    return open('unreachable')",
        "return text.lower().replace(' ', 'longerthan8')",
    ] {
        let source = format!("def page_key(text):\n    {payload}");
        assert!(signature(&source).is_err(), "Accepted unsupported syntax");
        assert!(check(task, &source).is_err());
    }
    let source = task["source"].as_str().unwrap();
    assert!(signature(&format!("{source}{}", " ".repeat(4096))).is_err());
    assert!(generate("codex", source, &[]).is_err());
    assert!(generate("fixture", source, &["unknown"]).is_err());
    let mut excessive = String::from("def value(x):\n");
    for i in 0..16 {
        excessive += &format!("    item{i} = x\n");
    }
    assert!(signature(&(excessive + "    return x")).is_err());
}
