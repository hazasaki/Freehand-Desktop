use std::{collections::BTreeSet, env, fs, io, path::PathBuf, process::Command};

// Only inspect the public static assets of Freehand listeners on this machine.
pub fn check() -> io::Result<bool> {
    println!("freehand-tree {}", env!("CARGO_PKG_VERSION"));
    let listeners = Command::new("ss").args(["-H", "-lntp"]).output()?;
    let mut ports = BTreeSet::new();
    for row in String::from_utf8_lossy(&listeners.stdout).lines() {
        if !row.contains("\"freehand\"") {
            continue;
        }
        if let Some(port) = row
            .split_whitespace()
            .nth(3)
            .and_then(|s| s.strip_prefix("127.0.0.1:"))
            .and_then(|s| s.parse::<u16>().ok())
        {
            ports.insert(port);
        }
    }
    let home = env::var_os("FREEHAND_HOME").map_or_else(
        || PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".freehand"),
        PathBuf::from,
    );
    let state = crate::native::read::<serde_json::Value>(&home.join("web.json"), 65536)
        .ok()
        .flatten();
    if let Some(port) = state
        .as_ref()
        .and_then(|v| v["url"].as_str())
        .and_then(|url| url.strip_prefix("http://127.0.0.1:"))
        .and_then(|s| s.split('/').next()?.parse::<u16>().ok())
    {
        ports.insert(port);
    }
    let mut found = false;
    for port in ports {
        let get = |path: &str| -> io::Result<String> {
            let res = Command::new("curl")
                .args([
                    "-q",
                    "--noproxy",
                    "*",
                    "-fsS",
                    "--max-time",
                    "2",
                    "--max-filesize",
                    "1000000",
                    &format!("http://127.0.0.1:{port}{path}"),
                ])
                .output()?;
            Ok(String::from_utf8_lossy(&res.stdout).into_owned())
        };
        let page = get("/")?;
        if !page.contains("<title>Freehand</title>") {
            continue;
        }
        let swarm =
            page.contains("/swarm.js") && get("/panels.js")?.contains("window.freehandSwarm.open");
        let media = page.contains("/media.js") && get("/media.js")?.contains("uploadMedia");
        let controls = swarm && get("/swarm.js")?.contains("swarm-controls-v6");
        let jj = get("/workbench.js")?.contains("Commit with Jujutsu");
        println!("port {port}: Swarm={swarm} Media={media} Controls={controls} Jujutsu={jj}");
        found |= swarm && media && controls && jj;
    }
    if !found {
        eprintln!(
            "No current web bundle detected. Launch freehand web in a new terminal; reloading an old host does not upgrade it."
        );
    }
    if let Some(s) = env::var_os("FREEHAND_SESSION") {
        let runs = fs::read_dir(s)?
            .flatten()
            .filter(|f| {
                f.file_name().to_string_lossy().starts_with("swarm-run-")
                    && f.path().extension().is_some_and(|e| e == "json")
            })
            .count();
        println!("Current conversation: {runs} swarm snapshots");
    }
    Ok(found)
}
