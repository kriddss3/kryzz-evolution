//! Routing is configuration only. A role or a model name is never an executable.
use serde_json::Value;

pub const ROLES: [&str; 3] = ["build", "critic", "reviewer"];

#[derive(Clone, Debug)]
pub struct Provider {
    pub id: String,
    pub title: String,
    pub roles: Vec<String>,
    pub via: Vec<String>,
    pub models: Vec<String>,
    pub billing: Option<String>,
    pub mode: Option<String>,
}

#[derive(Default, Clone, Debug)]
pub struct Catalog {
    pub providers: Vec<Provider>,
    pub source: String,
    legacy: bool,
}

fn metadata(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v[*k].as_str())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 60
                && !s.chars().any(char::is_control)
                && !looks_sensitive(s)
        })
        .map(str::to_owned)
}

fn identifiers(v: &Value) -> Vec<String> {
    let Some(list) = v.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|v| v.as_str().or_else(|| v["id"].as_str()))
        .filter(|id| valid_model(id))
        .map(String::from)
        .take(256)
        .collect()
}

fn legacy_roles(id: &str) -> Vec<String> {
    match id {
        "manual" | "alibaba" => &ROLES[..1],
        "rules" => &ROLES[1..],
        "opencode" | "codex" | "claude" | "orcarouter" | "openrouter" | "local" => &ROLES[..],
        _ => &[],
    }
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn legacy_via(id: &str) -> Vec<String> {
    let modes: &[&str] = match id {
        "manual" | "alibaba" => &["manual"],
        "rules" => &["rules"],
        "opencode" | "codex" | "claude" => &["cli"],
        "local" | "orcarouter" => &["opencode", "api"],
        "openrouter" => &["api"],
        _ => &[],
    };
    modes.iter().map(|s| s.to_string()).collect()
}

impl Catalog {
    pub fn legacy() -> Self {
        let providers = [
            "manual",
            "rules",
            "opencode",
            "codex",
            "claude",
            "local",
            "orcarouter",
            "openrouter",
            "alibaba",
        ]
        .iter()
        .map(|id| Provider {
            id: id.to_string(),
            title: id.to_string(),
            roles: legacy_roles(id),
            via: legacy_via(id),
            models: vec![],
            billing: None,
            mode: None,
        })
        .collect();
        Self {
            providers,
            source: "v0.2 documented routes · model availability unknown".into(),
            legacy: true,
        }
    }

    pub fn model_limit(&self) -> usize {
        if self.legacy {
            79
        } else {
            160
        }
    }

    fn opencode_source(&self, id: &str) -> Option<&Provider> {
        self.providers
            .iter()
            .find(|p| p.id == id && p.id != "opencode" && p.via.iter().any(|v| v == "opencode"))
    }

    pub fn billing(&self, id: &str, model: &str) -> (String, String) {
        let Some(provider) = self.providers.iter().find(|p| p.id == id) else {
            return ("Unknown".into(), "Unknown billing".into());
        };
        // OpenCode is an engine. Its service prefix determines the account
        // route. Never infer a service or its price from a model name.
        if id == "opencode" {
            let billing = match model.split_once('/') {
                None => "Select prefix".into(),
                Some((prefix, _)) => match self.opencode_source(prefix) {
                    Some(p) => self.billing(&p.id, "").1,
                    None => "Unknown billing".into(),
                },
            };
            return ("OpenCode CLI".into(), billing);
        }
        let (mode, billing) = match id {
            "manual" => ("Manual", "Operator"),
            "alibaba" => ("Interactive", "Token Plan"),
            "rules" => ("Offline", "No model"),
            "codex" => ("Codex CLI", "ChatGPT plan"),
            "claude" => ("Claude Code", "Anthropic API"),
            "orcarouter" => ("Direct API", "OrcaRouter API"),
            "openrouter" => ("Direct API", "OpenRouter API"),
            "local" => ("Local API", "Local endpoint"),
            _ => ("Unknown", "Unknown billing"),
        };
        (
            provider.mode.clone().unwrap_or_else(|| mode.into()),
            provider.billing.clone().unwrap_or_else(|| billing.into()),
        )
    }

    pub fn unknown() -> Self {
        Self {
            providers: vec![],
            source: "Unknown catalog · changes blocked until discovery succeeds".into(),
            legacy: false,
        }
    }

    /// Accept keyed or row-based JSON registries. Missing capability information
    /// for a new provider leaves it visible but unselectable.
    pub fn discover(doc: &Value) -> Self {
        let directory = doc.get("count").is_some();
        if directory
            && (!doc["providers"].is_array() || !doc["via"].is_null() || !doc["role"].is_null())
        {
            return Self::unknown();
        }
        let items = doc
            .get("providers")
            .or_else(|| doc.get("catalog"))
            .unwrap_or(doc);
        let rows: Vec<(&str, &Value)> = if let Some(obj) = items.as_object() {
            obj.iter()
                .filter(|(_, v)| v.is_object())
                .map(|(k, v)| (k.as_str(), v))
                .collect()
        } else if let Some(arr) = items.as_array() {
            arr.iter()
                .filter_map(|v| {
                    v.as_str()
                        .or_else(|| {
                            ["id", "provider", "name"]
                                .iter()
                                .find_map(|k| v[*k].as_str())
                        })
                        .map(|name| (name, v))
                })
                .collect()
        } else {
            return Self::unknown();
        };
        let mut providers: Vec<Provider> = vec![];
        for (id, row) in rows {
            if !valid_slug(id) || providers.iter().any(|p| p.id == id) {
                return Self::unknown();
            }
            let mut roles = match row.get("roles") {
                Some(v) => identifiers(v),
                None if directory => return Self::unknown(),
                None => legacy_roles(id),
            };
            roles.retain(|s| ROLES.contains(&s.as_str()));
            let via = match row.get("via") {
                Some(v) => identifiers(v),
                None if directory => return Self::unknown(),
                None => legacy_via(id),
            };
            if directory
                && (via.is_empty()
                    || roles.is_empty()
                    || via.iter().any(|v| {
                        !matches!(
                            v.as_str(),
                            "api" | "cli" | "opencode" | "manual" | "rules" | "native"
                        )
                    })
                    || !via.iter().any(|v| v != "opencode"))
            {
                return Self::unknown();
            }
            if row["enabled"] == false || row["configurable"] == false {
                roles.clear()
            }
            let title = metadata(row, &["title"]).unwrap_or_else(|| id.to_string());
            let api = via.iter().any(|v| v == "api")
                && id != "local"
                && row["variable"]
                    .as_str()
                    .is_some_and(|s| s.ends_with("_API_KEY"));
            // Only keep the display route. Never read, cache or forward the
            // named environment variable, endpoints or account configuration.
            let billing = metadata(
                row,
                &["billing_route", "billing", "cost_route", "billing_mode"],
            )
            .or_else(|| api.then(|| format!("{title} API")));
            let mode = metadata(row, &["mode", "interaction", "execution", "kind"])
                .or_else(|| api.then(|| "Direct API".into()));
            providers.push(Provider {
                id: id.into(),
                title,
                via,
                roles,
                models: identifiers(&row["models"]),
                billing,
                mode,
            });
        }
        if providers.is_empty()
            || providers.iter().all(|p| p.roles.is_empty())
            || (directory && doc["count"].as_u64() != Some(providers.len() as u64))
        {
            return Self::unknown();
        }
        Self {
            source: format!(
                "CLI catalog · {} providers · model availability unknown",
                providers.len()
            ),
            providers,
            legacy: false,
        }
    }
}

pub fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && !s.contains("..")
        && !s.ends_with('.')
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
        && !looks_sensitive(s)
}

pub(crate) fn looks_sensitive(s: &str) -> bool {
    let t = s.to_ascii_lowercase();
    [
        "sk-",
        "pk-",
        "rk-",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "akia",
        "asia",
        "xox",
        "bearer",
        "eyj",
        "password",
        "secret",
        "api_key",
    ]
    .iter()
    .any(|prefix| {
        t.split(['/', ':', '.'])
            .any(|part| part.starts_with(prefix))
    }) || [
        "gsk_", "csk-", "xai-", "nvapi-", "aiza", "hf_", "fw_", "tgp_", "sk_live_",
    ]
    .iter()
    .any(|prefix| {
        t.split(['/', ':', '.']).any(|part| {
            part.strip_prefix(prefix)
                .is_some_and(|suffix| suffix.len() >= 12)
        })
    }) || s.split(['/', ':', '.']).any(|part| part.len() >= 45)
}

pub fn valid_model(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.split('/').count() <= 9
        && s.split('/').all(|part| {
            part.as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
        })
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
        && !s.contains("..")
        && !s.to_ascii_lowercase().ends_with(":cloud")
        && !s.split(['/', ':']).any(|p| {
            matches!(
                p.to_ascii_lowercase().as_str(),
                "auto" | "auto-router" | "auto-route"
            )
        })
        && !looks_sensitive(s)
}

#[derive(Clone, Debug)]
pub struct Route {
    pub role: usize,
    pub provider: String,
    pub model: String,
    pub seconds: u32,
    pub tokens: u32,
    pub output: u32,
    pub port: u32,
}

impl Route {
    pub fn from(routes: &Value, role: usize) -> Self {
        let v = &routes[ROLES[role]];
        Self {
            role,
            provider: v["provider"].as_str().unwrap_or("unknown").into(),
            model: v["model"].as_str().unwrap_or("").into(),
            seconds: v["seconds"].as_u64().unwrap_or(60) as u32,
            tokens: v["tokens"].as_u64().unwrap_or(24000) as u32,
            output: v["output"].as_u64().unwrap_or(4096) as u32,
            port: v["port"].as_u64().unwrap_or(11434) as u32,
        }
    }

    pub fn local(&self) -> bool {
        self.provider == "local"
            || (self.provider == "opencode" && self.model.starts_with("local/"))
    }

    pub fn args(&self, registry: &Catalog) -> Result<Vec<String>, String> {
        let role = ROLES.get(self.role).ok_or("Unknown app role.")?;
        if !registry
            .providers
            .iter()
            .any(|p| p.id == self.provider && p.roles.iter().any(|s| s == role))
        {
            return Err("Unknown provider or unsupported role. Refresh the catalog.".into());
        }
        if !valid_model(&self.model)
            || self.model.len() > registry.model_limit()
            || (self.provider == "rules" && self.model != "signal-v1")
        {
            return Err("Use an explicit model ID. Never enter a key or account token.".into());
        }
        if matches!(self.provider.as_str(), "codex" | "claude")
            && (!(2..=48).contains(&self.model.len()) || self.model.contains(['/', ':']))
        {
            return Err("Use a single explicit CLI model ID.".into());
        }
        if self.provider == "opencode" {
            let service = self
                .model
                .split_once('/')
                .and_then(|(prefix, _)| registry.opencode_source(prefix));
            if !service.is_some_and(|p| p.roles.iter().any(|s| s == role))
                || (registry.legacy && self.model.split('/').count() > 3)
            {
                return Err(
                    "Use SERVICE/MODEL with a service that supports OpenCode for this role.".into(),
                );
            }
        }
        if !(1..=90).contains(&self.seconds)
            || !(1..=8192).contains(&self.output)
            || self.tokens < self.output
            || self.tokens > 100000
        {
            return Err("Check the time, total token and output limits.".into());
        }
        let mut args = vec![
            "app".into(),
            "route".into(),
            role.to_string(),
            self.provider.clone(),
            self.model.clone(),
            "--seconds".into(),
            self.seconds.to_string(),
            "--tokens".into(),
            self.tokens.to_string(),
            "--output".into(),
            self.output.to_string(),
        ];
        if self.local() {
            if !(1024..=65535).contains(&self.port) {
                return Err("Invalid loopback port.".into());
            }
            args.extend(["--port".into(), self.port.to_string()]);
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn catalog_forms_and_unknown_fallback() {
        let c = Catalog::discover(
            &json!({"providers":[{"id":"new","roles":["critic"],"models":["m1",{"id":"m2"}]}]}),
        );
        assert_eq!(c.providers[0].models, ["m1", "m2"]);
        assert_eq!(c.providers[0].roles, ["critic"]);
        assert!(Catalog::discover(&json!({"providers":[{"id":"mystery"}]}))
            .providers
            .is_empty());
        assert!(Catalog::discover(&json!({"version":3}))
            .providers
            .is_empty());
        let c = Catalog::discover(
            &json!({"providers":{"opencode":{"roles":["build"]},"local":{"roles":["build"]},"invalid-id":{"roles":[]}}}),
        );
        let mut r = Route::from(&Value::Null, 0);
        r.provider = "opencode".into();
        r.model = "local/test".into();
        assert!(r.args(&c).unwrap().contains(&"11434".into()));
        r.role = 1;
        assert!(r.args(&c).is_err());
    }
    #[test]
    fn v3_provider_modes_and_full_model_paths() {
        let c = Catalog::discover(&json!({"count":4,"providers":[
            {"id":"opencode","title":"OpenCode v2","roles":["build","critic"],"via":["cli"]},
            {"id":"fireworks","title":"Fireworks AI","roles":["build"],"via":["opencode","api"],"variable":"FIREWORKS_API_KEY"},
            {"id":"openrouter","title":"OpenRouter","roles":["build"],"via":["api"]},
            {"id":"future","roles":["critic"],"via":["api"]}
        ]}));
        assert_eq!(c.providers.len(), 4);
        assert_eq!(c.billing("fireworks", "").1, "Fireworks AI API");
        assert_eq!(c.billing("future", "").1, "Unknown billing");
        assert_eq!(
            c.billing("opencode", "openrouter/test").1,
            "Unknown billing"
        );
        let mut r = Route::from(&Value::Null, 0);
        r.provider = "opencode".into();
        r.model =
            "fireworks/accounts/sample-publisher-team/models/sample-family.demo-chat-0123456789"
                .into();
        assert!(r.model.len() > 79);
        assert_eq!(c.billing(&r.provider, &r.model).1, "Fireworks AI API");
        assert!(r.args(&c).is_ok());
        assert!(r.args(&Catalog::legacy()).is_err());
        r.role = 1;
        assert!(r.args(&c).is_err());
        r.role = 0;
        r.model = "openrouter/example".into();
        assert!(r.args(&c).is_err());
        assert!(Catalog::discover(
            &json!({"count":2,"providers":[{"id":"local","roles":["build"],"via":["api"]}]})
        )
        .providers
        .is_empty());
        assert!(Catalog::discover(
            &json!({"count":1,"providers":[{"id":"local","roles":["build"]}]})
        )
        .providers
        .is_empty());
    }
    #[test]
    fn safe_ids_and_role_validation() {
        for s in [
            "",
            "-p",
            "../../",
            "sk-testkey",
            "x&dir",
            "a\n",
            "foo bar",
            "x;ls",
            "--allow-live",
        ] {
            assert!(!valid_slug(s));
            assert!(!valid_model(s));
        }
        let mut r = Route::from(&Value::Null, 0);
        for model in [
            "svc/",
            "svc/:abc",
            "one/auto-route",
            "svc/a:AUTO",
            "auto-router/explicit",
            "local/a:CLOUD",
            "a/b/c/d/e/f/g/h/i/j",
            "local/gsk_0123456789ab",
        ] {
            assert!(!valid_model(model));
        }
        r.provider = "rules".into();
        r.model = "signal-v1".into();
        assert!(r.args(&Catalog::legacy()).is_err());
        r.role = 2;
        assert!(r.args(&Catalog::legacy()).is_ok());
        r.tokens = 15;
        assert!(r.args(&Catalog::legacy()).is_err());
    }
}

#[cfg(test)]
mod billing_tests {
    use super::*;
    #[test]
    fn payment_categories_do_not_imply_connection() {
        let catalog = Catalog::legacy();
        assert_eq!(catalog.billing("manual", "operator").0, "Manual");
        assert_eq!(catalog.billing("alibaba", "m").0, "Interactive");
        assert_eq!(catalog.billing("opencode", "local/dev").1, "Local endpoint");
        assert_eq!(
            catalog.billing("opencode", "orcarouter/vendor/model").1,
            "OrcaRouter API"
        );
        assert_eq!(catalog.billing("not-in-registry", "").1, "Unknown billing");
        let doc = serde_json::json!({"providers":[{"id":"extra","roles":["build"],"mode":"Interactive","billing_route":"Operator"}]});
        assert_eq!(
            Catalog::discover(&doc).billing("extra", "x"),
            ("Interactive".to_string(), "Operator".to_string())
        );
    }
}
