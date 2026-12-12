use crate::{Slot, State, Task, native, worker::git};
use serde_json::json;
use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::Command,
};

// Synthetic commits have no branch until the verifier gets its own worktree. Never touch the caller's index.
pub fn integrate(
    tasks: &[Task],
    states: &[State],
    base: &str,
    slot: &Slot,
    target: &Task,
) -> io::Result<String> {
    let mut head = base.to_owned();
    let mut inputs = Vec::new();
    let mut parents = vec![base];
    for (i, (t, state)) in tasks.iter().zip(states).enumerate() {
        if target.name != "verifier" && !target.dependencies().any(|p| p == i) {
            continue;
        }
        if target.name == "verifier" && t.name.split('/').next() == Some("verifier") {
            continue;
        }
        let State::Done(oid) = state else {
            return Err(io::Error::other(format!("{} did not succeed", t.name)));
        };
        inputs.push(json!({"task":t.name,"oid":oid}));
        if slot.jj {
            parents.push(oid);
            continue;
        }
        if oid == base || oid == &head {
            continue;
        }
        if head == base {
            head.clone_from(oid);
            continue;
        }
        let tree = git(Path::new("."), &["merge-tree", "--write-tree", &head, oid])
            .map_err(|e| io::Error::other(format!("integration blocked at {}: {e}", t.name)))?;
        let result = Command::new("git")
            .args([
                "commit-tree",
                &tree,
                "-p",
                &head,
                "-p",
                oid,
                "-m",
                "Swarm verification snapshot",
            ])
            .output()?;
        if !result.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&result.stderr).into_owned(),
            ));
        }
        String::from_utf8(result.stdout)
            .map_err(io::Error::other)?
            .trim()
            .clone_into(&mut head);
    }
    if slot.jj {
        head = crate::jj::integrate(slot, &parents)?;
    }
    native::put(
        &slot.dir.join("integration.json"),
        &json!({"commit":head,"inputs":inputs}),
    )?;
    Ok(head)
}

pub fn record(outcome: &str) -> io::Result<()> {
    if !matches!(outcome, "pass" | "fail") {
        return Err(io::Error::other("verdict must be pass or fail"));
    }
    let room = crate::mail::Room::open()?;
    let slot = room.verifier_dir()?;
    let mut evidence = String::new();
    io::stdin().take(4097).read_to_string(&mut evidence)?;
    if evidence.trim().is_empty() || evidence.len() > 4096 {
        return Err(io::Error::other(
            "provide 1..4096 bytes of test evidence on stdin",
        ));
    }
    let (dir, jj) = crate::jj::checkout()?;
    let head = if jj {
        crate::jj::parent(&dir)?
    } else {
        git(&dir, &["rev-parse", "HEAD"])?
    };
    if fs::read_to_string(slot.join("base"))?.trim() != head
        || fs::read_to_string(slot.join("status"))?.trim() != "running"
    {
        return Err(io::Error::other(
            "not verifying the assigned active snapshot",
        ));
    }
    native::put(
        &slot.join("verdict.json"),
        &json!({"result":outcome,"commit":head,"evidence":evidence.trim()}),
    )
}

pub fn outcome(dir: &Path) -> io::Result<serde_json::Value> {
    let missing = json!({"result":"not_verified"});
    let Some(value) = native::read::<serde_json::Value>(&dir.join("verdict.json"), 32_768)? else {
        return Ok(missing);
    };
    if value["commit"] != fs::read_to_string(dir.join("base"))?.trim()
        || value["evidence"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty())
        || !matches!(value["result"].as_str(), Some("pass" | "fail"))
    {
        return Ok(missing);
    }
    Ok(value)
}
