//! Static v0.4 provider contracts. Looking up or saving a route never reads a key,
//! probes a service or grants permission to execute a model.
use crate::{clean, Project};
use anyhow::{anyhow, bail, ensure, Result};
use clap::{Args, ValueEnum};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::LazyLock;
use unicode_casefold::UnicodeCaseFold;

const ALIBABA_ENDPOINTS: [&str; 2] = [
    "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
    "https://coding-intl.dashscope.aliyuncs.com/v1",
];

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Build,
    Critic,
    Reviewer,
}

impl Role {
    pub const ALL: [Self; 3] = [Self::Build, Self::Critic, Self::Reviewer];

    pub fn name(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Critic => "critic",
            Self::Reviewer => "reviewer",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Via {
    Native,
    Opencode,
    Api,
    Cli,
    Manual,
    Rules,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Provider {
    pub id: String,
    pub title: String,
    pub via: Vec<Via>,
    pub roles: Vec<Role>,
    /// Public environment variable name only.
    pub variable: Option<String>,
    pub base_url: Option<String>,
    pub docs: String,
    pub note: String,
    pub new: bool,
}

pub fn registry() -> &'static [Provider] {
    static ROWS: LazyLock<Vec<Provider>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../data/providers.json"))
            .expect("invalid embedded provider metadata")
    });
    &ROWS
}

fn provider(id: &str, role: Role) -> Result<&'static Provider> {
    registry()
        .iter()
        .find(|p| p.id == id && p.roles.contains(&role))
        .ok_or_else(|| anyhow!("Unknown provider or unsupported role. See providers --role."))
}

#[derive(Args, Clone, Debug, Default)]
pub struct Filter {
    /// Search titles, or enter a provider ID for an exact match.
    pub query: Option<String>,
    #[arg(long, value_enum)]
    pub via: Option<Via>,
    #[arg(long, value_enum)]
    pub role: Option<Role>,
    /// Only show the 31 additions in v0.3.
    #[arg(long)]
    pub new: bool,
}

pub fn catalog(args: &Filter) -> Result<Value> {
    let query = args.query.as_deref().unwrap_or_default();
    let folded: String = query.case_fold().collect();
    let term = folded.trim();
    let mut matches = Vec::new();
    for mut row in registry().iter().cloned() {
        if matches!(args.role, Some(Role::Critic | Role::Reviewer)) {
            row.via.retain(|v| *v != Via::Native);
        }
        if (args.new && !row.new)
            || args.role.is_some_and(|r| !row.roles.contains(&r))
            || args.via.is_some_and(|v| !row.via.contains(&v))
        {
            continue;
        }
        if row.id == term {
            matches = vec![row];
            break;
        }
        let title = format!("{} {}", row.id, row.title);
        if title.case_fold().collect::<String>().contains(term) {
            matches.push(row);
        }
    }
    Ok(json!({"count": matches.len(), "providers": matches, "role": args.role, "via": args.via}))
}

/// Keep the reference catalog stable for embedders. CLI discovery also
/// distinguishes usable project operations from stored role metadata.
pub fn project_catalog(args: &Filter) -> Result<Value> {
    let mut v = catalog(args)?;
    for row in v["providers"].as_array_mut().unwrap() {
        let id = row["id"].as_str().unwrap();
        row["project_build"] = json!(match id {
            "manual" | "alibaba" => "manual",
            "codex" => "codex_interactive",
            "native" => "blocked_native",
            _ if crate::direct::service(id).is_some() => "direct_api",
            _ => "unavailable",
        });
    }
    Ok(v)
}

#[derive(Args, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RouteArgs {
    #[arg(value_enum)]
    role: Role,
    /// Use providers --role to see the allowed IDs.
    provider: String,
    /// Exact model ID. OpenCode requires SERVICE/MODEL.
    model: Option<String>,
    #[arg(long, default_value_t = 60)]
    seconds: u32,
    #[arg(long, default_value_t = 24000)]
    tokens: u32,
    #[arg(long, default_value_t = 4096)]
    output: u32,
    /// Only for local loopback servers.
    #[arg(long)]
    port: Option<u16>,
    /// Only for a documented Alibaba interactive endpoint.
    #[arg(long)]
    endpoint: Option<String>,
}

fn check_model(model: &str) -> Result<()> {
    clean(model, 160, false)?;
    let lower = model.to_ascii_lowercase();
    ensure!(
        model.split('/').count() <= 9
            && model
                .split('/')
                .all(|s| s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric))
            && model
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._:-/".contains(&b))
            && !model.contains("..")
            && !lower.ends_with(":cloud")
            && !lower
                .split([':', '/'])
                .any(|s| matches!(s, "auto" | "auto-router" | "auto-route")),
        "Select an explicit model identifier."
    );
    Ok(())
}

/// Construction requires complete validation. Never deserialize a saved route directly.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct Route(RouteArgs);

impl Route {
    pub fn resolve(mut args: RouteArgs) -> Result<Self> {
        provider(&args.provider, args.role)?;
        let model = match (args.provider.as_str(), args.model.as_deref()) {
            ("rules", None | Some("signal-v1")) => "signal-v1",
            ("rules", _) => bail!("The rules reviewer has no model setting."),
            ("manual", None) => "operator",
            (_, Some(id)) => id,
            _ => bail!("Select an explicit model identifier."),
        };
        check_model(model)?;
        if matches!(args.provider.as_str(), "codex" | "claude") {
            ensure!(
                (2..=48).contains(&model.len()) && !model.contains(['/', ':']),
                "Use a single explicit CLI model."
            );
        }
        let service = if matches!(args.provider.as_str(), "opencode" | "native") {
            let (id, _) = model
                .split_once('/')
                .ok_or_else(|| anyhow!("Use SERVICE/MODEL for OpenCode."))?;
            let via = if args.provider == "native" {
                Via::Native
            } else {
                Via::Opencode
            };
            ensure!(
                provider(id, args.role)?.via.contains(&via),
                "Unsupported OpenCode service for this route."
            );
            id
        } else {
            &args.provider
        };
        ensure!(
            (1..=90).contains(&args.seconds)
                && (1..=8192).contains(&args.output)
                && (args.output..=100000).contains(&args.tokens),
            "Use 1–90 seconds and up to 8192 output tokens within 100000 total tokens."
        );
        if service == "local" {
            ensure!(
                *args.port.get_or_insert(11434) >= 1024,
                "Use a dedicated loopback port."
            );
        } else {
            ensure!(
                args.port.is_none(),
                "Only the local route can override its port."
            );
        }
        if service == "alibaba" {
            let endpoint = args
                .endpoint
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(ALIBABA_ENDPOINTS[0]);
            ensure!(
                ALIBABA_ENDPOINTS.contains(&endpoint),
                "Use a documented interactive Token Plan endpoint."
            );
            args.endpoint = Some(endpoint.into());
        } else {
            ensure!(args.endpoint.is_none(), "Gateway origins are fixed.");
        }
        args.model = Some(model.into());
        Ok(Self(args))
    }

    /// Reject even omitted fields that would be legal defaults at the command line.
    pub fn from_saved(value: &Value) -> Result<Self> {
        let args =
            serde_json::from_value(value.clone()).map_err(|_| anyhow!("Invalid saved route."))?;
        let route = Self::resolve(args)?;
        ensure!(
            serde_json::to_value(&route)? == *value,
            "Incomplete saved route."
        );
        Ok(route)
    }

    pub fn role(&self) -> Role {
        self.0.role
    }

    pub fn provider(&self) -> &str {
        &self.0.provider
    }

    pub fn model(&self) -> &str {
        self.0.model.as_deref().expect("resolved model")
    }

    /// The service prefix identifies the billing route, even when OpenCode is the engine.
    pub fn service(&self) -> &str {
        if matches!(self.provider(), "opencode" | "native") {
            self.model().split_once('/').expect("validated service").0
        } else {
            self.provider()
        }
    }

    pub fn check_usage(&self, input: u32, output: u32, elapsed: std::time::Duration) -> Result<()> {
        ensure!(
            output <= self.0.output
                && input
                    .checked_add(output)
                    .is_some_and(|n| n <= self.0.tokens)
                && elapsed < std::time::Duration::from_secs(self.0.seconds.into()),
            "Role budget exceeded."
        );
        Ok(())
    }
}

pub fn configure(p: &mut Project, args: &RouteArgs) -> Result<Value> {
    p.check()?;
    let route = Route::resolve(args.clone())?;
    let role = route.role().name();
    let value = serde_json::to_value(&route)?;
    routes(p)?; // Never write through malformed state or silently replace a corrupted route.
    p.data["routes"][role] = value.clone();
    p.save("role-selected", &format!("{role}/{}", route.provider()))?;
    Ok(value)
}

pub fn routes(p: &Project) -> Result<Value> {
    let mut result = json!({});
    if let Some(records) = p.data.get("routes") {
        ensure!(
            records.as_object().is_some_and(|map| map
                .keys()
                .all(|k| Role::ALL.iter().any(|role| role.name() == k))),
            "Invalid saved role map."
        );
    }
    for role in Role::ALL {
        let route = match p.data["routes"].get(role.name()) {
            Some(v) => Route::from_saved(v)?,
            None => Route::resolve(RouteArgs {
                role,
                provider: if role == Role::Build {
                    "manual"
                } else {
                    "rules"
                }
                .into(),
                model: None,
                seconds: 60,
                tokens: 24000,
                output: 4096,
                port: None,
                endpoint: None,
            })?,
        };
        ensure!(role == route.role(), "Mismatched saved role.");
        result[role.name()] = serde_json::to_value(route)?;
    }
    Ok(result)
}

pub fn client_preset(value: &Value) -> Result<Value> {
    let route = Route::from_saved(value)?;
    Ok(match route.provider() {
        "manual" => json!({"mode": "manual", "model": route.model()}),
        "alibaba" => {
            json!({"mode": "interactive-only", "model": route.model(), "base_url": route.0.endpoint})
        }
        _ => bail!("Use a manual or interactive build route for handoff."),
    })
}
