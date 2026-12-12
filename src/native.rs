//! Session-scoped data contract between the Rust scheduler and Freehand's authenticated drawer.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

#[derive(Default, Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub model: Option<String>,
    pub effort: Option<String>,
}
impl Route {
    pub fn validate(&self) -> io::Result<()> {
        if self.model.as_ref().is_some_and(|m| {
            m.is_empty()
                || m.len() > 160
                || m.starts_with('-')
                || !m
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._:+/@-".contains(&c))
        }) {
            return Err(io::Error::other("Invalid model ID"));
        }
        if self
            .effort
            .as_deref()
            .is_some_and(|v| !matches!(v, "none" | "low" | "medium" | "high" | "xhigh" | "max"))
        {
            return Err(io::Error::other("Unsupported effort"));
        }
        Ok(())
    }
    pub fn overlay(&mut self, other: &Self) {
        if other.model.is_some() {
            self.model.clone_from(&other.model);
        }
        if other.effort.is_some() {
            self.effort.clone_from(&other.effort);
        }
    }
}
pub fn read<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> io::Result<Option<T>> {
    let f = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !f.metadata()?.is_file() {
        return Err(io::Error::other("expected a regular file"));
    }
    let mut buf = Vec::new();
    f.take(limit + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err(io::Error::other("JSON exceeds size limit"));
    }
    serde_json::from_slice(&buf)
        .map(Some)
        .map_err(io::Error::other)
}
pub fn put(path: &Path, data: &Value) -> io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(&serde_json::to_vec(data)?)?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
type Routes = BTreeMap<String, Route>;
fn routes(dir: &Path) -> io::Result<Routes> {
    Ok(read(&dir.join("swarm-routes.json"), 131_072)?.unwrap_or_default())
}
pub fn apply_routes(tasks: &mut [crate::Task]) -> io::Result<()> {
    let (prefs, policy) = if let Some(dir) = env::var_os("FREEHAND_SESSION") {
        let prefs = routes(Path::new(&dir))?;
        let policy = crate::policy::Policy::load(Path::new(&dir))?;
        (prefs, policy)
    } else {
        (Routes::new(), crate::policy::Policy::default())
    };
    for t in tasks {
        if let Some(requested) = &t.requested {
            t.route = requested.clone();
        }
        let pinned =
            t.route.model.is_some() || prefs.get(&t.name).is_some_and(|r| r.model.is_some());
        t.inputs = if t.required.is_empty() {
            crate::router::detect(&t.prompt)
        } else {
            t.required
                .iter()
                .copied()
                .chain([crate::router::Input::Text])
                .collect()
        };
        policy.route(t);
        if let Some(r) = prefs.get(&t.name) {
            r.validate()?;
            t.route.overlay(r);
        }
        crate::router::select(t, &policy.models, pinned)?;
    }
    Ok(())
}
pub fn valid_task(s: &str) -> bool {
    s.len() <= 512
        && s.split('/').all(|p| {
            !p.is_empty()
                && p.len() <= 64
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
fn run_id(s: &str) -> bool {
    s.split_once('-').is_some_and(|(a, b)| {
        !a.is_empty()
            && !b.is_empty()
            && s.len() <= 48
            && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
    })
}
pub fn bridge(action: &str) -> io::Result<()> {
    let dir = env::current_dir()?;
    let mut data = Vec::new();
    io::stdin().take(4097).read_to_end(&mut data)?;
    if data.len() > 4096 {
        return Err(io::Error::other("request too large"));
    }
    let req: Value = serde_json::from_slice(&data)?;
    let mut prefs = routes(&dir)?;
    if action == "native-route" {
        update(&dir, &req, &mut prefs)?;
        println!("{{\"ok\":true}}");
        return Ok(());
    }
    let mut ids = Vec::new();
    for e in fs::read_dir(&dir)? {
        let e = e?;
        let n = e.file_name();
        let Some(id) = n
            .to_str()
            .and_then(|n| n.strip_prefix("swarm-run-"))
            .and_then(|n| n.strip_suffix(".json"))
            .filter(|s| run_id(s))
        else {
            continue;
        };
        if e.file_type()?.is_file() {
            ids.push(id.to_string());
        }
    }
    ids.sort_unstable_by(|a, b| b.cmp(a));
    ids.truncate(64);
    let requested = req["run"].as_str().unwrap_or("");
    let id = if requested.is_empty() {
        ids.first()
    } else {
        Some(
            ids.iter()
                .find(|id| id.as_str() == requested)
                .ok_or_else(|| io::Error::other("Unknown run in this conversation"))?,
        )
    };
    let mut state = if let Some(id) = id {
        read::<Value>(&dir.join(format!("swarm-run-{id}.json")), 8_000_000)?
    } else {
        None
    };
    if let (Some(run), Some(snapshot)) = (id, &mut state) {
        let pulse = read::<u64>(&dir.join(format!("swarm-run-{run}.pulse")), 64)
            .ok()
            .flatten();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        snapshot["stale"] =
            json!(snapshot["finished"] != true && pulse.is_none_or(|t| now.saturating_sub(t) > 20));
    }
    println!(
        "{}",
        json!({"runs":ids,"swarm":state,"routes":prefs,"policy":crate::policy::Policy::load(&dir)?})
    );
    Ok(())
}

fn update(dir: &Path, req: &Value, prefs: &mut Routes) -> io::Result<()> {
    if let Some(op) = req["op"].as_str() {
        if op == "policy" {
            let p: crate::policy::Policy = serde_json::from_value(req["policy"].clone())?;
            p.validate()?;
            put(&dir.join("swarm-policy.json"), &json!(p))?;
        } else {
            let id = req["run"]
                .as_str()
                .filter(|s| run_id(s))
                .ok_or_else(|| io::Error::other("invalid run"))?;
            let room = crate::mail::Room::owner(id, dir)?;
            let task = req["task"]
                .as_str()
                .ok_or_else(|| io::Error::other("missing task"))?;
            let snapshot = read::<Value>(&dir.join(format!("swarm-run-{id}.json")), 8_000_000)?
                .ok_or_else(|| io::Error::other("unknown run"))?;
            let pulse =
                read::<u64>(&dir.join(format!("swarm-run-{id}.pulse")), 64)?.unwrap_or_default();
            if crate::lifecycle::now().saturating_sub(pulse) > 20 {
                return Err(io::Error::other("coordinator offline"));
            }
            if snapshot["finished"] != false {
                return Err(io::Error::other("run has finished"));
            }
            if op == "post" {
                room.post(task, req["body"].as_str().unwrap_or(""))?;
            } else {
                room.control(task, op)?;
            }
        }
    } else {
        let task = req["task"]
            .as_str()
            .filter(|s| valid_task(s))
            .ok_or_else(|| io::Error::other("Invalid task path"))?;
        let r: Route = serde_json::from_value(req["route"].clone())?;
        r.validate()?;
        if r.model.is_none() && r.effort.is_none() {
            prefs.remove(task);
        } else {
            prefs.insert(task.into(), r);
        }
        if prefs.len() > 128 {
            return Err(io::Error::other("Maximum 128 task presets"));
        }
        put(&dir.join("swarm-routes.json"), &json!(prefs))?;
    }
    Ok(())
}
