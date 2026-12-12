//! Signals go only to our own unreaped child group, never to a PID supplied by the client.
use crate::{Slot, native};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn signal(child: &Child, sig: &str) -> io::Result<()> {
    let status = Command::new("/bin/kill")
        .args([sig, "--", &format!("-{}", child.id())])
        .stderr(Stdio::null())
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("worker has already exited"))
    }
}
fn count(dir: &Path) -> u8 {
    (1..=crate::mail::LIMIT)
        .take_while(|i| dir.join("inbox").join(i.to_string()).is_file())
        .last()
        .unwrap_or(0)
}

pub fn request(dir: &Path, op: &str) -> io::Result<()> {
    let current = fs::read_to_string(dir.join("status"))?;
    if !matches!(
        (current.trim(), op),
        ("running", "pause" | "stop") | ("paused" | "sleeping", "resume" | "stop")
    ) {
        return Err(io::Error::other(
            "worker changed state; refresh before retrying",
        ));
    }
    let mut f = fs::File::create_new(dir.join("command"))?;
    f.write_all(op.as_bytes())
}

// Sleep is interruptible by an addressed post, not by public traffic or a manual pause.
pub fn sleep(dir: &Path, seconds: u64) -> io::Result<()> {
    if !(1..=300).contains(&seconds) || fs::read_to_string(dir.join("status"))?.trim() != "running"
    {
        return Err(io::Error::other(
            "sleep requires a live worker and 1..300 seconds",
        ));
    }
    let read = (1..=crate::mail::LIMIT)
        .take_while(|n| dir.join(format!("inbox/read-{n}")).exists())
        .last()
        .unwrap_or(0);
    if count(dir) > read {
        return Ok(());
    }
    native::put(
        &dir.join("sleep"),
        &json!({"until":now()+seconds,"after":read}),
    )?;
    let deadline = now() + seconds + 2;
    while dir.join("sleep").exists() && now() <= deadline {
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}
fn supervise(slot: &Slot, child: &mut Child, timeout: u64) -> io::Result<()> {
    let start = Instant::now();
    let dir = &slot.dir;
    let cmd = dir.join("command");
    let nap = dir.join("sleep");
    let mut paused = false;
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other(format!(
                    "freehand {status}; see stderr.log"
                )))
            };
        }
        if timeout > 0 && start.elapsed().as_secs() >= timeout {
            return Err(io::Error::other("worker time limit reached"));
        }
        let op = fs::read_to_string(&cmd).unwrap_or_default();
        if !op.is_empty() {
            fs::remove_file(&cmd)?;
        }
        if op == "stop" {
            return Err(io::Error::other("stopped by coordinator"));
        }
        if op == "pause" && !paused {
            signal(child, "-STOP")?;
            paused = true;
            slot.status("paused")?;
        }
        let sleep = native::read::<Value>(&nap, 128)?;
        let wake = sleep.as_ref().is_some_and(|v| {
            now() >= v["until"].as_u64().unwrap_or_default()
                || u64::from(count(dir)) > v["after"].as_u64().unwrap_or_default()
        });
        if op == "resume" || wake {
            if paused && op == "resume" {
                signal(child, "-CONT")?;
                paused = false;
            }
            if sleep.is_some() {
                fs::remove_file(&nap)?;
            }
            if !paused {
                slot.status("running")?;
            }
        } else if sleep.is_some()
            && !paused
            && fs::read_to_string(dir.join("status"))?.trim() == "running"
        {
            slot.status("sleeping")?;
        }
        thread::sleep(Duration::from_millis(120));
    }
}

// Only the final text and numeric counters leave the JSON reader. Discard tool arguments and deltas.
fn collect(stream: impl io::Read, dir: &Path) -> io::Result<()> {
    let mut log = fs::File::create(dir.join("activity.log"))?;
    let mut reply = fs::File::create(dir.join("reply.md"))?;
    for line in BufReader::new(stream).lines() {
        let line = line?;
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match v["type"].as_str() {
            Some("model_call" | "tool_start" | "retry" | "compaction") => {
                writeln!(log, "{} {}", now(), v["type"])?;
            }
            Some("result") => {
                if let Some(s) = v["summary"].as_str() {
                    writeln!(reply, "{s}")?;
                }
                let u = &v["usage"];
                let input = u["input_tokens"].as_u64();
                let output = u["output_tokens"].as_u64();
                let tokens = input
                    .zip(output)
                    .map(|(a, b)| a.saturating_add(b))
                    .filter(|n| *n > 0);
                native::put(
                    &dir.join("usage.json"),
                    &json!({"model":v["model"].as_str(),"tokens":tokens,"input":input,"output":output,"calls":u["model_calls"].as_u64(),"tools":u["tool_calls"].as_u64(),"cost":u["cost_usd"].as_f64().filter(|n|*n>0.)}),
                )?;
            }
            _ => (),
        }
    }
    Ok(())
}
pub fn run(cmd: &mut Command, slot: &Slot, timeout: u64) -> io::Result<()> {
    let dir = &slot.dir;
    native::put(&dir.join("started"), &json!(now()))?;
    let mut child = cmd
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| io::Error::other(format!("cannot start freehand: {e}")))?;
    let stream = child.stdout.take().unwrap();
    thread::scope(|scope| {
        let reader = scope.spawn(|| collect(stream, dir));
        let result = supervise(slot, &mut child, timeout);
        if result.is_err() && child.try_wait()?.is_none() {
            // Freehand handles Ctrl-C by cancelling its current Bash session, which has a separate process group.
            let _ = signal(&child, "-INT");
            let _ = signal(&child, "-CONT");
            for _ in 0..20 {
                if child.try_wait()?.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            if child.try_wait()?.is_none() {
                let _ = signal(&child, "-KILL");
                let _ = child.kill();
                child.wait()?;
            }
        }
        native::put(&dir.join("ended"), &json!(now()))?;
        result?;
        reader
            .join()
            .map_err(|_| io::Error::other("worker output reader failed"))??;
        if !dir.join("usage.json").is_file() {
            return Err(io::Error::other("missing Freehand result event"));
        }
        Ok(())
    })
}
