use crate::router::Input;
use std::collections::BTreeSet;
use std::{fs, io, io::Read, path::Path};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub name: String,
    pub route: crate::native::Route,
    pub parent: Option<usize>,
    pub prompt: String,
    #[serde(default)]
    pub after: Vec<usize>,
    #[serde(default)]
    pub required: BTreeSet<Input>,
    #[serde(default)]
    pub inputs: BTreeSet<Input>,
    #[serde(default)]
    pub requested: Option<crate::native::Route>,
}
impl Task {
    pub fn dependencies(&self) -> impl Iterator<Item = usize> + '_ {
        self.parent.into_iter().chain(self.after.iter().copied())
    }
}
#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Worker {
    model: Option<String>,
    effort: Option<String>,
    #[serde(default)]
    inputs: BTreeSet<Input>,
    #[serde(default)]
    after: BTreeSet<String>,
}

pub fn load(root: &Path) -> io::Result<Vec<Task>> {
    let mut tasks = Vec::new();
    visit(root, None, &mut tasks)?;
    if tasks.is_empty() {
        return Err(io::Error::other(
            "empty plan: expected directories containing task.md",
        ));
    }
    // A stable topological order keeps retries and the nested-plan contract simple.
    let mut sorted: Vec<Task> = Vec::new();
    let mut pending = Vec::new();
    for t in &tasks {
        let cfg: Worker =
            crate::native::read(&root.join(&t.name).join("worker.json"), 4096)?.unwrap_or_default();
        let mut deps = cfg.after;
        if let Some(p) = t.parent {
            deps.insert(tasks[p].name.clone());
        }
        if deps.iter().any(|d| {
            !tasks.iter().any(|x| x.name == *d)
                || (d.split('/').next() == Some("verifier") && !t.name.starts_with("verifier/"))
        }) {
            return Err(io::Error::other(format!(
                "{}: unknown or post-verification dependency",
                t.name
            )));
        }
        let mut next = t.clone();
        next.route = crate::native::Route {
            model: cfg.model,
            effort: cfg.effort,
        };
        next.route.validate()?;
        next.requested = Some(next.route.clone());
        next.required = cfg.inputs;
        pending.push((next, deps));
    }
    while !pending.is_empty() {
        let i = pending
            .iter()
            .position(|(_, deps)| deps.iter().all(|d| sorted.iter().any(|t| &t.name == d)))
            .ok_or_else(|| io::Error::other("dependency cycle in swarm plan"))?;
        let (mut t, deps) = pending.remove(i);
        t.parent = t
            .parent
            .and_then(|p| sorted.iter().position(|s| s.name == tasks[p].name));
        t.after = sorted
            .iter()
            .enumerate()
            .filter_map(|(j, s)| (Some(j) != t.parent && deps.contains(&s.name)).then_some(j))
            .collect();
        sorted.push(t);
    }
    Ok(sorted)
}

fn visit(dir: &Path, parent: Option<usize>, tasks: &mut Vec<Task>) -> io::Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        if parent.is_some()
            && (entry.file_name() == "task.md" || entry.file_name() == "worker.json")
        {
            continue;
        }
        let path = entry.path();
        let invalid = |msg| io::Error::other(format!("{}: {msg}", path.display()));
        let slug = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("invalid name"))?;
        if !entry.file_type()?.is_dir()
            || slug.len() > 64
            || !slug
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(invalid(
                "expected a task directory named with a-z, 0-9 or - (max 64)",
            ));
        }
        if tasks.len() >= 128 {
            return Err(invalid("maximum 128 tasks per run"));
        }
        let file = path.join("task.md");
        if !fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
            return Err(invalid("expected a regular task.md"));
        }
        let mut prompt = String::new();
        fs::File::open(file)?
            .take(65537)
            .read_to_string(&mut prompt)?;
        if prompt.trim().is_empty() || prompt.len() > 65536 {
            return Err(invalid("empty brief or brief larger than 64 KiB"));
        }
        let name = parent.map_or_else(|| slug.clone(), |i| format!("{}/{slug}", tasks[i].name));
        let index = tasks.len();
        tasks.push(Task {
            name,
            route: crate::native::Route::default(),
            after: vec![],
            required: BTreeSet::new(),
            inputs: BTreeSet::new(),
            requested: None,
            parent,
            prompt,
        });
        visit(&path, Some(index), tasks)?;
    }
    Ok(())
}
