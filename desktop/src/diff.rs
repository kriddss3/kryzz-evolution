//! Expand the CLI's context-free unified diff against the bundled training
//! function only. Never open paths contained in the diff or apply it to disk.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

pub const SUITE: &str = include_str!("../fixtures/retry.json");
pub static TASK: LazyLock<Value> = LazyLock::new(|| {
    let suite: Value = serde_json::from_str(SUITE).expect("embedded fixture");
    suite["tasks"][0].clone()
});

pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

#[derive(Debug, Clone)]
pub struct Line {
    pub sign: char,
    pub number: usize,
    pub code: String,
}

pub fn source() -> &'static str {
    TASK["source"].as_str().expect("training function")
}

pub fn plain() -> Vec<Line> {
    source()
        .lines()
        .enumerate()
        .map(|(i, line)| Line {
            sign: ' ',
            number: i + 1,
            code: line.into(),
        })
        .collect()
}

fn range(s: &str, prefix: char) -> Option<(usize, usize)> {
    let body = s.strip_prefix(prefix)?;
    let (n, count) = body.split_once(',').unwrap_or((body, "1"));
    let (n, count) = (n.parse::<usize>().ok()?, count.parse::<usize>().ok()?);
    Some((if count == 0 { n } else { n.checked_sub(1)? }, count))
}

pub fn expand(diff: &str, hash: &str) -> Option<Vec<Line>> {
    let old: Vec<_> = source().lines().collect();
    let mut lines = diff.lines();
    let mut rows = Vec::new();
    let mut pos = 0;
    let mut next = 0;
    if !diff.is_empty() {
        if lines.next() != Some("--- a/retry_policy.py")
            || lines.next() != Some("+++ b/retry_policy.py")
        {
            return None;
        }
        while let Some(h) = lines.next() {
            let (a, b) = h
                .strip_prefix("@@ ")?
                .strip_suffix(" @@")?
                .split_once(' ')?;
            let (start, n) = range(a, '-')?;
            let (to, m) = range(b, '+')?;
            if start < pos
                || start > old.len()
                || n > old.len() - start
                || m > 256
                || to != next + start - pos
            {
                return None;
            }
            while pos < start {
                rows.push(Line {
                    sign: ' ',
                    number: next + 1,
                    code: old[pos].into(),
                });
                pos += 1;
                next += 1;
            }
            for _ in 0..n {
                if lines.next()?.strip_prefix('-')? != old[pos] {
                    return None;
                }
                rows.push(Line {
                    sign: '-',
                    number: pos + 1,
                    code: old[pos].into(),
                });
                pos += 1;
            }
            for _ in 0..m {
                let code = lines.next()?.strip_prefix('+')?;
                rows.push(Line {
                    sign: '+',
                    number: next + 1,
                    code: code.into(),
                });
                next += 1;
            }
        }
    }
    for line in &old[pos..] {
        next += 1;
        rows.push(Line {
            sign: ' ',
            number: next,
            code: line.to_string(),
        });
    }
    let candidate: String = rows
        .iter()
        .filter(|l| l.sign != '-')
        .map(|l| format!("{}\n", l.code))
        .collect();
    (digest(&candidate) == hash).then_some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_stale_or_foreign_diffs() {
        let hash = digest(source());
        assert!(expand("", &hash).is_some());
        assert!(expand("", "unverified").is_none());
        assert!(expand("--- a/else.py\n+++ b/else.py\n", &hash).is_none());
        assert!(expand(
            "--- a/retry_policy.py\n+++ b/retry_policy.py\n@@ -3 +3 @@\n-bad\n+x",
            &hash
        )
        .is_none());
    }
}
