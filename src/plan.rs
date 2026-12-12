use std::{fs, io, io::Read, path::Path};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub name: String,
    pub route: crate::native::Route,
    pub parent: Option<usize>,
    pub prompt: String,
}

pub fn load(root: &Path) -> io::Result<Vec<Task>> {
    let mut tasks = Vec::new();
    visit(root, None, &mut tasks)?;
    if tasks.is_empty() {
        return Err(io::Error::other(
            "empty plan: expected directories containing task.md",
        ));
    }
    Ok(tasks)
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
        let route: crate::native::Route =
            crate::native::read(&path.join("worker.json"), 4096)?.unwrap_or_default();
        route.validate()?;
        tasks.push(Task {
            name,
            route,
            parent,
            prompt,
        });
        visit(&path, Some(index), tasks)?;
    }
    Ok(())
}
