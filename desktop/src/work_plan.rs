//! A local draft. Selecting an entry only reads that file. Building a Selection
//! compares the displayed text with disk before presenting the approval sheet.
use crate::{
    companion::Diagnostic,
    job::{Engine, Files, Selection},
    owner::{self, Entry, Res},
    routing::Route,
    runtime::{Binding, Core, Cores},
    Options,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    env,
    path::{Path, PathBuf},
};

pub struct Draft {
    pub folder: String,
    pub manifest: String,
    pub home: PathBuf,
    pub root: PathBuf,
    pub sub: PathBuf,
    pub entries: Vec<Entry>,
    pub files: Files,
    pub editable: BTreeSet<String>,
    pub inspect: String,
    pub project: String,
    pub goal: String,
    pub tags: String,
    pub steps: String,
    pub checks: String,
    pub route: Route,
    pub opencode: bool,
    pub account: crate::job::codex::Account,
    pub model: String,
    pub helper: Diagnostic,
    pub objective: String,
    pub task_id: String,
    pub startup: Res<crate::paired::Info>,
    pub cli: Res<Binding>,
    pub grader: String,
    pub function: String,
    pub module: String,
    pub inputs: [String; 4],
}
pub fn display(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
fn sibling(name: &str) -> PathBuf {
    env::current_exe()
        .map(|p| p.with_file_name(format!("{name}{}", env::consts::EXE_SUFFIX)))
        .unwrap_or_default()
}
fn strings(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
fn pass_home(p: &Path) -> bool {
    p.is_absolute()
        && !p.components().any(|s| {
            s.as_os_str().eq_ignore_ascii_case(".kryzz-evolution")
                || matches!(s, std::path::Component::ParentDir)
        })
}
impl Draft {
    pub fn new(o: &Options) -> Self {
        let cores = Cores::from_options(o);
        let cli = if o.rust_cli.is_some() || cores.packaged {
            cores
                .select(Core::Rust, "workbench".into())
                .binding()
                .cloned()
        } else {
            crate::paired::direct()
        };
        let home = o
            .rust_home
            .clone()
            .or_else(|| env::home_dir().map(|p| p.join(".kryzz-native")))
            .filter(|p| pass_home(p))
            .unwrap_or_default();
        let startup = cli
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|b| crate::paired::discover(b, &home));
        let helper = Diagnostic {
            executable: o
                .engine
                .clone()
                .unwrap_or_else(|| sibling("kryzz-native-engine")),
            image: o.engine_image.clone().unwrap_or_default(),
        };
        Self {
            home,
            cli,
            helper,
            route: Route::Manual,
            opencode: false,
            account: Default::default(),
            startup,
            objective: String::new(),
            task_id: "work-task".into(),
            model: "operator".into(),
            grader: o
                .grader
                .clone()
                .unwrap_or_else(|| "node:24-bookworm".into()),
            folder: o.folder.as_deref().map(display).unwrap_or_default(),
            manifest: o.owner.as_deref().map(display).unwrap_or_default(),
            root: PathBuf::new(),
            sub: PathBuf::new(),
            entries: Vec::new(),
            files: Files::new(),
            editable: BTreeSet::new(),
            inspect: String::new(),
            project: o.project.clone().unwrap_or_else(|| "web-app".into()),
            goal: String::new(),
            steps: "Keep unrelated behavior and public exports intact.".into(),
            tags: "browser".into(),
            checks: "[]".into(),
            function: String::new(),
            module: String::new(),
            inputs: Default::default(),
        }
    }
    pub fn browse(&mut self, sub: PathBuf) -> Res<()> {
        if sub.is_absolute()
            || sub
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err("Choose a folder within this project.".into());
        }
        self.entries = owner::browse(&self.root.join(&sub))?;
        self.sub = sub;
        Ok(())
    }
    pub fn open(&mut self, load: bool) -> Res<()> {
        let root = PathBuf::from(self.folder.trim());
        let entries = owner::browse(&root)?;
        let plan = if load {
            let path = Path::new(self.manifest.trim());
            if path.starts_with(&root) {
                return Err("Move private checks outside the source folder.".into());
            }
            let v = owner::manifest(path)?;
            if v["split"] != "work" {
                return Err("Choose a work manifest. Keep evaluation cases private.".into());
            }
            let files = owner::freeze(&root, &v)?;
            Some((v, files))
        } else {
            None
        };
        let changed = self.root != root;
        self.root = root;
        self.entries = entries;
        self.sub.clear();
        self.files.clear();
        self.editable.clear();
        self.inspect.clear();
        self.module.clear();
        self.function.clear();
        self.inputs = Default::default();
        if let Some((v, files)) = plan {
            self.task_id = v["id"].as_str().unwrap_or_default().into();
            if self.project == "web-app" {
                self.project = self.task_id.clone();
            }
            self.objective = v["goal"].as_str().unwrap_or_default().into();
            self.goal = if owner::direction(&self.objective).is_ok() {
                self.objective.clone()
            } else {
                String::new()
            };
            if let Some(dir) = Path::new(self.manifest.trim())
                .parent()
                .filter(|d| d.parent() == Some(self.home.as_path()))
            {
                self.goal = owner::read_text(&dir.join("direction.txt"), 1600)?;
                self.project = owner::read_text(&dir.join("project.txt"), 48)?;
                let ticket = owner::metadata(&dir.join("ticket.json"), 65536)?;
                let (route, model) = if ticket["schema"] == "kryzz.codex-job/v1" {
                    self.account.forget();
                    (Route::Codex, ticket["model"].as_str().unwrap_or_default())
                } else {
                    (
                        Route::parse(ticket["route"]["provider"].as_str().unwrap_or_default())?,
                        ticket["route"]["model"].as_str().unwrap_or_default(),
                    )
                };
                route.validate(model)?;
                self.opencode = ticket["interactive"]["mode"] == "user_operated";
                self.route = route;
                self.model = model.to_string();
            }
            self.steps = strings(&v["steps"]).collect::<Vec<_>>().join("\n");
            self.tags = strings(&v["tags"]).collect::<Vec<_>>().join(", ");
            self.checks = serde_json::to_string_pretty(&v["checks"])
                .map_err(|_| "Check format unavailable.")?;
            self.editable = strings(&v["editable"]).map(str::to_string).collect();
            self.files = files;
            self.inspect = self.files.keys().next().cloned().unwrap_or_default();
        } else if changed || !self.objective.is_empty() {
            if !self.goal.is_empty() || self.checks != "[]" {
                self.goal.clear();
                self.steps = "Keep unrelated behavior and public exports intact.".into();
                self.tags = "browser".into();
                self.project = "web-app".into();
            }
            self.checks = "[]".into();
            self.task_id = "work-task".into();
            self.objective.clear();
        }
        Ok(())
    }
    pub fn select(&mut self, path: &str) -> Res<()> {
        if self.files.contains_key(path) {
            self.files.remove(path);
            self.editable.remove(path);
            if self.inspect == path {
                self.inspect.clear();
            }
            if self.module == path {
                self.module.clear();
            }
            return Ok(());
        }
        if self.files.len() >= 32 {
            return Err("Choose up to 32 files.".into());
        }
        let s = owner::source(&self.root, path)?;
        if self.files.values().map(String::len).sum::<usize>() + s.len() > 192 * 1024 {
            return Err("Choose up to 192 KiB of source.".into());
        }
        self.files.insert(path.into(), s);
        self.inspect = path.into();
        Ok(())
    }
    pub fn pair(&mut self) -> Res<()> {
        if !self.files.contains_key(&self.module) || self.function.trim().is_empty() {
            return Err("Select a module and name its exported JavaScript function.".into());
        }
        let mut parsed = owner::parse(&self.checks)?;
        let list = parsed.as_array_mut().ok_or("Use a JSON list of checks.")?;
        for (i, case) in self.inputs.chunks(2).enumerate() {
            let args = owner::parse(&case[0])
                .map_err(|_| "Enter a JSON argument list for both checks.")?;
            if !args.is_array() {
                return Err("Arguments must be a JSON list.".into());
            }
            let expected = owner::parse(&case[1])
                .map_err(|_| "Enter both expected results as JSON.".to_owned())?;
            let id = format!(
                "{}-{}",
                if i == 0 { "preserve" } else { "target" },
                list.len() + 1
            );
            list.push(
                json!({"id":id,"kind":"call","file":self.module,"name":self.function.trim(),
                "args":args,"expect":expected,"signal":"state","protected":i==0}),
            );
        }
        self.checks =
            serde_json::to_string_pretty(&parsed).map_err(|_| "Could not serialize checks.")?;
        self.inputs = Default::default();
        Ok(())
    }
    pub fn document(&self) -> Res<Value> {
        if self.root.as_os_str().is_empty() || Path::new(self.folder.trim()) != self.root {
            return Err(
                "Open the trusted source folder first. A changed path needs a new selection."
                    .into(),
            );
        }
        if self.files.is_empty() || self.editable.is_empty() {
            return Err("Select source files and allow changes to at least one.".into());
        }
        if self.goal.trim().is_empty() {
            return Err("Describe the change in the task prompt.".into());
        }
        let checks = owner::parse(&self.checks)?;
        if checks.as_array().is_none_or(|a| a.len() < 2) {
            return Err("Add a protected check and a target check under Verification.".into());
        }
        let steps: Vec<_> = self
            .steps
            .lines()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect();
        let tags: Vec<_> = self
            .tags
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .collect();
        let objective = if self.objective.is_empty() {
            self.goal.trim()
        } else {
            self.objective.as_str()
        };
        let owner = json!({"schema":"kryzz.app/v2","id":self.task_id,"split":"work","goal":objective,
            "build":"esm-link","steps":steps,"tags":tags,"checks":checks,"files":self.files.keys().collect::<Vec<_>>(),"editable":self.editable});
        if owner::freeze(&self.root, &owner)? != self.files {
            return Err("Source changed. Reopen it to review the current files.".into());
        }
        Ok(owner)
    }
    pub fn direct_available(&self) -> bool {
        self.startup.as_ref().is_ok_and(|v| v.direct)
    }
    pub fn codex_available(&self) -> bool {
        self.startup.as_ref().is_ok_and(|v| v.codex)
    }
    pub fn choose_route(&mut self, route: Route) -> Res<()> {
        if route == Route::Codex && !self.codex_available() {
            return Err("This CLI does not advertise the reviewed Codex contract.".into());
        }
        if route.direct() && !self.direct_available() {
            return Err("This CLI does not advertise the reviewed direct API contract.".into());
        }
        if self.route != route {
            self.route = route;
            self.account.forget();
            self.opencode = false;
            self.model = if route == Route::Manual {
                "operator".to_string()
            } else {
                String::new()
            };
        }
        Ok(())
    }
    pub fn selection(&self) -> Res<Selection> {
        self.for_review(false)
    }
    pub fn for_review(&self, archive: bool) -> Res<Selection> {
        if self.route == Route::Codex && !self.codex_available() {
            return Err("Interactive Codex unavailable for this CLI.".into());
        }
        if self.route.direct() && !self.direct_available() {
            return Err("Direct coding unavailable for the current CLI.".into());
        }
        self.route.validate(&self.model)?;
        let owner = self.document()?;
        let binding = self.cli.clone()?;
        let scope = Selection {
            owner,
            files: self.files.clone(),
            root: self.root.clone(),
            project: self.project.clone(),
            storage: self.home.clone(),
            prompt: self.goal.split_whitespace().collect::<Vec<_>>().join(" "),
            engine: Engine {
                binding,
                client: if self.route != Route::Codex {
                    None
                } else if archive {
                    Some(crate::job::codex::Client::Archived)
                } else {
                    Some(self.account.client()?)
                },
                provider: self.route.id().into(),
                opencode: self.route == Route::Manual && self.opencode,
                model: self.model.trim().to_owned(),
            },
        };
        scope.verify()?;
        Ok(scope)
    }
}
