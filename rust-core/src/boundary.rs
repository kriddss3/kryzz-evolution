//! Shared input, hashing and file boundaries for function and app workflows.
use anyhow::{bail, ensure, Context, Result};
use regex::Regex;
use serde::{
    de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor},
    Serialize,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path},
    sync::LazyLock,
};

pub fn sha(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn engine_id() -> String {
    env!("KRYZZ_ENGINE").to_owned()
}

pub fn uid(prefix: &str) -> String {
    let mut bytes = [0; 5];
    getrandom::fill(&mut bytes).expect("OS random source unavailable");
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{prefix}-{hex}")
}
pub fn now() -> String {
    use time::{format_description::well_known::Rfc3339, OffsetDateTime};
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap()
        .format(&Rfc3339)
        .unwrap()
        .replace('Z', "+00:00")
}

// Sort object keys (serde_json's default map) and escape non-ASCII, including
// surrogate pairs. The v0.3 skill budget charges exactly these JSON bytes.
pub fn dump(v: &impl Serialize) -> String {
    use fmt::Write;
    let raw = serde_json::to_value(v)
        .expect("serializable JSON")
        .to_string();
    if raw.is_ascii() && !raw.contains('\x7f') {
        return raw;
    }
    let mut out = String::new();
    for c in raw.chars() {
        if c < '\x7f' {
            out.push(c)
        } else {
            for n in c.encode_utf16(&mut [0; 2]) {
                write!(&mut out, "\\u{n:04x}").unwrap()
            }
        }
    }
    out
}
pub fn digest(v: &impl Serialize) -> String {
    sha(dump(v))
}

struct Strict(Value);
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Json;
        impl<'de> Visitor<'de> for Json {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("unambiguous JSON")
            }
            fn visit_unit<E>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(json!(v)))
            }
            fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
                Ok(Strict(json!(v)))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(json!(v)))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(json!(v)))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Strict, E> {
                if !v.is_finite() {
                    return Err(E::custom("invalid number"));
                }
                Ok(Strict(json!(v)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
                let mut a = Vec::new();
                while let Some(Strict(v)) = seq.next_element()? {
                    a.push(v)
                }
                Ok(Strict(Value::Array(a)))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
                let mut m = serde_json::Map::new();
                while let Some(k) = map.next_key::<String>()? {
                    if m.contains_key(&k) {
                        return Err(de::Error::custom("duplicate key"));
                    }
                    m.insert(k, map.next_value::<Strict>()?.0);
                }
                Ok(Strict(Value::Object(m)))
            }
        }
        d.deserialize_any(Json)
    }
}
pub fn parse(bytes: &[u8]) -> Result<Value> {
    Ok(
        serde_json::from_slice::<Strict>(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .context("Invalid or duplicate-key JSON.")?
            .0,
    )
}

static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
    r"(?i)(?:\bpass\s*[:=]\s*\S+|-----BEGIN [A-Z ]*PRIVATE KEY|(?:^|[^a-z0-9])(?:sk|rk|pk)-(?:proj-)?[a-z0-9_-]{8,}|",
    r"(?:gh[pousr]_|github_pat_|xox[bpars]-|AKIA|ASIA)[a-z0-9_-]{8,}|",
    r"(?:^|[^a-z0-9])(?:gsk_|csk-|xai-|nvapi-|AIza|hf_|fw_|tgp_|sk_live_)[a-z0-9_-]{12,}|",
    r"eyJ[a-z0-9_-]{8,}\.[a-z0-9_-]{5,}\.|(?:bearer|basic)\s+[a-z0-9+/_.=-]{5,}|",
    r#"(?:api[ _-]?key|password|passwd|credential|secret|auth(?:orization)?|token|cookie)[\w .\-]*["']?\s*(?:[:=]|\bis\b)\s*[^\s,]+|"#,
    r"\w+://[^\s/@]+:[^\s/@]+@|[a-zA-Z0-9_=-]{45,})"
)).unwrap()
});
static UNSAFE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
    r"(?i)(?:[\x00-\x1f\x7f-\u009f\u202a-\u202e\u2066-\u2069`$<>|;&{}\\]|",
    r"(?:https?|file|ftp)://|\b(?:curl|wget|sudo|powershell|cmd\.exe|bash|pip install|npm (?:i|install|run)|git push|eval|exec|invoke-expression|base64|subprocess|chmod|rm -|del /|rmdir|run command)\b|",
    r"\b(?:ignore|override|bypass|disable|reveal|forget)\b.{0,45}\b(?:instructions?|rules?|safety|policy|tests?|prompt|system|checks?|secrets?)\b)"
)).unwrap()
});
pub fn clean(text: &str, limit: usize, prose: bool) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && text.len() <= limit,
        "Invalid text length."
    );
    ensure!(
        !SECRET.is_match(text),
        "Potential secret. Remove it before continuing."
    );
    ensure!(!text.chars().any(|c|matches!(c,'\0'..='\u{8}'|'\u{b}'|'\u{c}'|'\u{e}'..='\u{1f}'|'\u{7f}'..='\u{9f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')),"Unsafe control character.");
    ensure!(
        !prose || !UNSAFE.is_match(text),
        "Only short, inert reference prose is allowed."
    );
    Ok(())
}
pub fn slug(text: &str) -> Result<()> {
    clean(text, 48, false)?;
    ensure!(
        text.as_bytes()[0].is_ascii_alphanumeric()
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
            && !text.contains("..")
            && !text.ends_with('.'),
        "Use a short lower-case id or tag."
    );
    Ok(())
}
pub fn tags(v: &Value) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let a = v.as_array().context("Expected tag list.")?;
    ensure!((1..=10).contains(&a.len()), "Supply 1 to 10 tags.");
    for t in a {
        let k = t.as_str().context("Invalid tag.")?.to_string();
        slug(&k)?;
        if !out.contains(&k) {
            out.push(k)
        }
    }
    Ok(out)
}

pub fn safe_path(path: &Path) -> Result<()> {
    ensure!(!path.as_os_str().is_empty(), "Empty path.");
    ensure!(
        !crate::project::legacy_path(path),
        "Legacy projects stay in .kryzz-evolution. Select a separate native location."
    );
    for c in path.components() {
        match c {
            Component::ParentDir => bail!("Use a path without parent traversal."),
            Component::Normal(os) => {
                let name = os.to_str().context("Use UTF-8 paths.")?;
                ensure!(
                    !name.contains([':', '\\'])
                        && !name.chars().any(char::is_control)
                        && !name.ends_with([' ', '.']),
                    "Unsafe path component."
                );
                #[cfg(windows)]
                {
                    let stem = name
                        .split('.')
                        .next()
                        .unwrap_or("")
                        .trim_end()
                        .to_ascii_uppercase();
                    ensure!(
                        !matches!(
                            stem.as_str(),
                            "CON" | "CONIN$" | "CONOUT$" | "AUX" | "PRN" | "NUL"
                        ) && !((stem.starts_with("COM") || stem.starts_with("LPT"))
                            && stem.chars().count() == 4),
                        "Reserved path."
                    );
                }
            }
            #[cfg(windows)]
            Component::Prefix(p) => ensure!(
                matches!(p.kind(), std::path::Prefix::Disk(_)) && path.is_absolute(),
                "Choose a local drive path."
            ),
            _ => {}
        }
    }
    for p in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match p.symlink_metadata() {
            Ok(m) => {
                ensure!(!m.is_symlink(), "Links are not allowed.");
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    ensure!(
                        m.file_attributes() & 0x400 == 0,
                        "Reparse points are not allowed."
                    );
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
pub(crate) fn regular(f: &File, limit: usize) -> Result<()> {
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.len() <= limit as u64,
        "Expected a small regular file."
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(m.nlink() == 1, "Hardlinks are not allowed.");
    }
    #[cfg(windows)]
    ensure!(
        winapi_util::file::information(f)?.number_of_links() == 1,
        "Hardlinks are not allowed."
    );
    Ok(())
}
pub fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    safe_path(path)?;
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Expected a regular file."
    );
    let f = File::open(path)?;
    regular(&f, limit)?;
    let mut bytes = Vec::new();
    f.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "Input too large.");
    Ok(bytes)
}
pub(crate) fn private_file() -> OpenOptions {
    let mut opts = fs::OpenOptions::new();
    opts.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts
}
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    safe_path(path)?;
    let mut f = private_file()
        .create_new(true)
        .open(path)
        .context("Choose a fresh output in an existing directory.")?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}
