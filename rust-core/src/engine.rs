//! Planning and interfaces for a future sandboxed engine. Its supplied
//! adapter is offline. Approved direct transport lives in the project workflow.
//! A plan never carries credentials or execution authority.
use crate::{
    digest,
    providers::{Role, Route},
    work, Project,
};
use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// The normal tool loop belongs to a separate OpenCode CLI process.
    #[default]
    #[serde(rename = "native_opencode")]
    NativeOpenCode,
    /// v0.4's single structured response, with tools disabled.
    StructuredOpenCode,
    DirectApi,
    Codex,
    Claude,
}

#[derive(Debug, Serialize)]
pub struct Invocation {
    pub route: Route,
    pub engine: Engine,
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub invocations: Vec<Invocation>,
    pub requires_spend: bool,
    pub reserved_calls: u8,
    pub step_cap: Option<u8>,
    pub execution: &'static str,
}

/// Count automatic roles, including local models, before doing any work.
/// Manual exchange and offline rules use zero model calls. A new service must
/// be in the compiled registry and explicitly support the requested role.
pub fn plan(routes: &Value, max_calls: u8) -> Result<Plan> {
    plan_with_steps(routes, max_calls, None)
}

pub fn plan_with_steps(routes: &Value, max_calls: u8, steps: Option<u8>) -> Result<Plan> {
    let native = routes["build"]["provider"] == "native";
    ensure!(
        matches!((native, steps), (false, None) | (true, Some(2..=8))),
        "Use --steps 2 to 8 only with a native build route."
    );
    ensure!(
        max_calls <= if native { 10 } else { 3 },
        "Invalid model call limit."
    );
    ensure!(
        routes
            .as_object()
            .is_some_and(|r| r.len() == Role::ALL.len()),
        "Expected exactly the three app roles."
    );
    let mut invocations = Vec::new();
    for role in Role::ALL {
        let route = Route::from_saved(&routes[role.name()])?;
        ensure!(route.role() == role, "Mismatched saved role.");
        let engine = match route.provider() {
            "rules" | "alibaba" | "manual" => continue,
            "opencode" => Engine::StructuredOpenCode,
            "native" => Engine::NativeOpenCode,
            "codex" => Engine::Codex,
            "claude" => Engine::Claude,
            _ => Engine::DirectApi,
        };
        invocations.push(Invocation { route, engine });
    }
    let reserved_calls = invocations.len() as u8 + steps.unwrap_or(1) - 1;
    ensure!(
        reserved_calls <= max_calls,
        "The configured roles exceed --max-calls."
    );
    Ok(Plan {
        execution: if invocations.is_empty() {
            "manual"
        } else if invocations.len() == 1
            && invocations[0].route.role() == Role::Build
            && crate::direct::service(invocations[0].route.provider()).is_some()
            && crate::chat::validate_model(
                invocations[0].route.provider(),
                invocations[0].route.model(),
            )
            .is_ok()
        {
            "project_approval_required"
        } else if invocations.len() == 1
            && invocations[0].route.role() == Role::Build
            && invocations[0].route.provider() == "codex"
            && crate::codex::model_allowed(invocations[0].route.model())
        {
            "interactive_handoff_required"
        } else {
            "blocked"
        },
        reserved_calls,
        step_cap: steps,
        requires_spend: invocations.iter().any(|job| job.route.service() != "local"),
        invocations,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Search {
    #[default]
    Disabled,
    ParallelWeb,
    ParallelImages,
}

/// An immutable reference to approved advice. Keep catalog discovery separate
/// from execution. Loading a skill must never authorize its tools.
#[derive(Debug, Serialize)]
pub struct SkillRef {
    pub key: String,
    pub version: u32,
    /// Digest of the exact public record selected for the task prompt.
    pub content_sha256: String,
}

pub trait SkillCatalog {
    fn approved_for(&self, tags: &[String], max_tokens: u32) -> Result<Vec<SkillRef>>;
}

/// Read-only projection of this project's active function lessons. Reuse the
/// training selector so eligibility, rank, version and budget cannot diverge.
impl SkillCatalog for Project {
    fn approved_for(&self, tags: &[String], max_tokens: u32) -> Result<Vec<SkillRef>> {
        let selected = work::retrieve(&self.active()?, &json!(tags), max_tokens as usize)?;
        selected
            .iter()
            .map(|row| {
                Ok(SkillRef {
                    key: row["key"]
                        .as_str()
                        .context("Invalid skill key.")?
                        .to_owned(),
                    version: row["version"]
                        .as_u64()
                        .context("Invalid skill version.")?
                        .try_into()?,
                    content_sha256: digest(row),
                })
            })
            .collect()
    }
}

/// The adapter receives an already filtered public packet. No project, owner
/// checks, credential store, command template or production path is passed.
pub struct EngineRequest<'a> {
    pub invocation: &'a Invocation,
    pub public_packet: &'a [u8],
    pub reply_schema: &'a Value,
    pub skills: &'a [SkillRef],
    pub search: Search,
}

/// Restricted progress metadata for a future desktop event sink. Raw engine
/// output stays out of notifications, and progress cannot confer approval.
#[derive(Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EngineEvent {
    Started {
        role: Role,
    },
    Step {
        index: u32,
    },
    Usage {
        input_tokens: u32,
        output_tokens: u32,
    },
}

pub trait EngineAdapter {
    /// Return untrusted reply bytes for a separate validator and independent grader.
    fn run(
        &self,
        request: EngineRequest<'_>,
        emit: &mut dyn FnMut(EngineEvent) -> Result<()>,
    ) -> Result<Vec<u8>>;
}

pub struct Offline;

impl EngineAdapter for Offline {
    fn run(
        &self,
        request: EngineRequest<'_>,
        _emit: &mut dyn FnMut(EngineEvent) -> Result<()>,
    ) -> Result<Vec<u8>> {
        ensure!(
            request.search == Search::Disabled,
            "Parallel search is unavailable."
        );
        bail!("Live engine execution requires a verified sandbox and is unavailable in this build.")
    }
}
