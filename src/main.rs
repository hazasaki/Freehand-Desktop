use std::fmt::Write;
mod board;
mod doctor;
mod graph;
mod jj;
mod lifecycle;
mod mail;
mod policy;
mod recovery;
mod router;
use recovery::Plan;
mod media;
mod native;
mod plan;
mod verify;
mod worker;

use plan::Task;
use std::{
    env, fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::mpsc,
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = "freehand-tree doctor\nfreehand-tree control RUN TASK pause|resume|stop\nfreehand-tree retry RUN\nfreehand-tree sleep SECONDS\nfreehand-tree plan TASKS_DIR\nfreehand-tree run [--jobs N] TASKS_DIR\nCoordinator session: freehand-tree board RUN_ID | post RUN_ID TO (stdin)\nVerifier: freehand-tree verdict pass|fail (test evidence on stdin)\nWithin a worker worktree: freehand-tree peers | board | send TASK_OR_@all (text on stdin) | inbox [AFTER_ID]\n\nEach task is a directory with task.md; subdirectories depend on its commit.\nRun from a Jujutsu workspace (@-) or Git checkout (HEAD). Default: 2 concurrent sessions (1..16).";

enum State {
    Pending,
    Running,
    Done(String),
    Failed,
    Blocked,
}

struct Slot {
    jj: bool,
    dir: PathBuf,
    branch: String,
}

impl Slot {
    fn status(&self, text: &str) -> io::Result<()> {
        fs::write(self.dir.join("status.tmp"), format!("{text}\n"))?;
        fs::rename(self.dir.join("status.tmp"), self.dir.join("status"))
    }
}

fn prepare(
    task: &Task,
    tasks: &[Task],
    states: &[State],
    root: &str,
    slot: &Slot,
) -> io::Result<Option<String>> {
    let mut base = root;
    for p in task.dependencies() {
        match &states[p] {
            State::Failed | State::Blocked => {
                return Err(io::Error::other(if task.parent == Some(p) {
                    "parent did not succeed"
                } else {
                    "dependency did not succeed"
                }));
            }
            State::Done(oid) => base = oid,
            _ => return Ok(None),
        }
    }
    if task.name == "verifier" || !task.after.is_empty() {
        return verify::integrate(tasks, states, root, slot, task).map(Some);
    }
    Ok(Some(base.to_owned()))
}

fn schedule(
    plan: &Plan,
    slots: &[Slot],
    reuse: &[Option<String>],
    panel: &mut board::Board,
) -> io::Result<(bool, u64)> {
    let (tasks, jobs, root) = (&plan.tasks, plan.jobs, plan.root.as_str());
    let mut spent = plan.spent;
    let mut states: Vec<_> = (0..tasks.len())
        .map(|i| {
            reuse
                .get(i)
                .and_then(Clone::clone)
                .map_or(State::Pending, State::Done)
        })
        .collect();
    let (tx, rx) = mpsc::channel();
    let mut running = 0;
    thread::scope(|scope| -> io::Result<()> {
        loop {
            for (i, task) in tasks.iter().enumerate() {
                if running == jobs {
                    break;
                }
                if !matches!(states[i], State::Pending) {
                    continue;
                }
                if plan.policy.tokens > 0 && spent >= plan.policy.tokens {
                    slots[i].status(if spent == u64::MAX {
                        "blocked: token usage unavailable"
                    } else {
                        "blocked: token budget reached"
                    })?;
                    states[i] = State::Blocked;
                    continue;
                }
                if task.name == "verifier"
                    && tasks.iter().zip(&states).any(|(t, s)| {
                        t.name.split('/').next() != Some("verifier")
                            && matches!(s, State::Pending | State::Running)
                    })
                {
                    continue;
                }
                let slot = &slots[i];
                let base = match prepare(task, tasks, &states, root, slot) {
                    Ok(Some(oid)) => oid,
                    Ok(None) => continue,
                    Err(e) => {
                        slot.status(&format!("blocked: {e}"))?;
                        eprintln!("blocked {}: {e}", task.name);
                        states[i] = State::Blocked;
                        continue;
                    }
                };
                slot.status("running")?;
                states[i] = State::Running;
                running += 1;
                eprintln!("start   {} -> {}", task.name, slot.branch);
                let tx = tx.clone();
                scope.spawn(move || {
                    let result = worker::execute(task, &base, slot, plan.policy.seconds);
                    let _ = tx.send((i, result));
                });
            }
            if running == 0 {
                if states.iter().any(|s| matches!(s, State::Pending)) {
                    continue;
                }
                break;
            }
            panel.render(tasks, false)?;
            let (i, result) = match rx.recv_timeout(std::time::Duration::from_millis(800)) {
                Ok(pair) => pair,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(e) => return Err(io::Error::other(e)),
            };
            running -= 1;
            spent = recovery::charge(&slots[i], spent, plan.policy.tokens)?;
            states[i] = complete(&tasks[i], &slots[i], result)?;
        }
        Ok(())
    })?;
    panel.render(tasks, true)?;
    if let Some(i) = tasks.iter().position(|t| t.name == "verifier") {
        let outcome = verify::outcome(&slots[i].dir)?;
        eprintln!("verdict: {}", outcome["result"]);
        if outcome["result"] != "pass" {
            return Ok((false, spent));
        }
    }
    Ok((states.iter().all(|s| matches!(s, State::Done(_))), spent))
}

fn state_root() -> io::Result<PathBuf> {
    Ok(env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .ok_or_else(|| io::Error::other("set XDG_STATE_HOME or HOME"))?
        .join("freehand-tree"))
}

fn guard() -> io::Result<()> {
    // Git hooks may export these; inheriting them could direct writes to the caller's index.
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_NAMESPACE",
        "GIT_OBJECT_DIRECTORY",
    ] {
        if env::var_os(key).is_some() {
            return Err(io::Error::other(format!(
                "unset {key} before starting a run"
            )));
        }
    }
    Ok(())
}
fn run(plan: &Plan, reuse: &[Option<String>]) -> io::Result<bool> {
    let (repo, base, tasks) = (&plan.repo, &plan.root, &plan.tasks);
    let state = state_root()?;
    if state.starts_with(repo) {
        return Err(io::Error::other(
            "set XDG_STATE_HOME outside the target repo",
        ));
    }
    fs::create_dir_all(&state)?;
    let state = state.canonicalize()?;
    if state.starts_with(repo) {
        return Err(io::Error::other("state directory resolves inside repo"));
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let id = format!("{}-{}", now.as_nanos(), std::process::id());
    let run = state.join(&id);
    fs::DirBuilder::new().mode(0o700).create(&run)?;
    let _lock = recovery::save(&run, plan)?;
    println!("run: {}", run.display());
    fs::write(run.join("base"), format!("{base}\n"))?;
    let mut index = String::from(if plan.jj {
        "task\tworkspace\tdirectory\n"
    } else {
        "task\tbranch\tdirectory\n"
    });
    let mut slots = Vec::new();
    for (i, task) in tasks.iter().enumerate() {
        let key = format!("{i:03}-{}", task.name.rsplit('/').next().unwrap_or("task"));
        let slot = Slot {
            dir: run.join(&key),
            jj: plan.jj,
            branch: if plan.jj {
                format!("fh-{id}-{key}")
            } else {
                format!("fh/{id}/{key}")
            },
        };
        fs::create_dir(&slot.dir)?;
        fs::create_dir(slot.dir.join("inbox"))?;
        if let Some(Some(oid)) = reuse.get(i) {
            if slot.jj {
                jj::add(&slot, &[oid])?;
            } else {
                worker::git(repo, &["branch", &slot.branch, oid])?;
            }
            slot.status(&format!("done {oid}"))?;
            fs::write(slot.dir.join("reused"), oid)?;
        } else {
            slot.status("pending")?;
        }
        writeln!(index, "{}\t{}\t{key}", task.name, slot.branch).map_err(io::Error::other)?;
        slots.push(slot);
    }
    fs::write(run.join("tasks.tsv"), index)?;
    fs::create_dir(run.join("broadcast"))?;
    fs::create_dir(run.join("coordinator"))?;
    fs::create_dir(run.join("coordinator/inbox"))?;
    if let Some(session) = env::var_os("FREEHAND_SESSION") {
        fs::write(
            run.join("owner"),
            PathBuf::from(session)
                .canonicalize()?
                .as_os_str()
                .as_encoded_bytes(),
        )?;
    }
    let mut panel = board::Board::new(&run, &id, tasks, &slots)?;
    panel.render(tasks, false)?;
    println!("swarm-ui: {}", panel.path().display());
    let (ok, spent) = schedule(plan, &slots, reuse, &mut panel)?;
    if !ok
        && let Some(i) = tasks.iter().position(|t| t.name == "verifier")
        && slots
            .iter()
            .all(|s| fs::read_to_string(s.dir.join("status")).is_ok_and(|s| s.starts_with("done ")))
        && let Some(next) = plan.repair(&id, &verify::outcome(&slots[i].dir)?, spent)?
    {
        eprintln!("repair round {} from {id}", next.round);
        return self::run(&next, &[]);
    }
    Ok(ok)
}

fn cli() -> io::Result<bool> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || matches!(&args[..], [s] if s == "--help" || s == "-h") {
        println!("{HELP}");
        return Ok(true);
    }
    match args.as_slice() {
        [cmd, id] if cmd == "retry" => {
            guard()?;
            return recovery::retry(id);
        }
        [cmd, id, t, op] if cmd == "control" => {
            return mail::Room::coordinator(id)?.control(t, op).map(|()| true);
        }
        [cmd, s] if cmd == "sleep" => {
            return mail::Room::open()?
                .sleep(s.parse().map_err(io::Error::other)?)
                .map(|()| true);
        }
        [cmd] if cmd == "doctor" => return doctor::check(),
        [cmd, value] if cmd == "verdict" => return verify::record(value).map(|()| true),
        [cmd, ext, size] if cmd == "media-ingest" => {
            return media::ingest(ext, size.parse().map_err(io::Error::other)?).map(|()| true);
        }
        [action] if matches!(action.as_str(), "native-state" | "native-route") => {
            return native::bridge(action).map(|()| true);
        }
        [cmd, id, to] if cmd == "post" => {
            return mail::Room::coordinator(id)?.send(to).map(|()| true);
        }
        [cmd, id] if cmd == "board" => return mail::Room::coordinator(id)?.board().map(|()| true),
        [cmd] if cmd == "board" => return mail::Room::open()?.board().map(|()| true),
        [cmd] if cmd == "peers" => return mail::Room::open()?.peers().map(|()| true),
        [cmd, to] if cmd == "send" => return mail::Room::open()?.send(to).map(|()| true),
        [cmd] if cmd == "inbox" => return mail::Room::open()?.inbox(0).map(|()| true),
        [cmd, after] if cmd == "inbox" => {
            let after = after
                .parse()
                .ok()
                .filter(|n| *n <= mail::LIMIT)
                .ok_or_else(|| io::Error::other("expected inbox cursor from 0 to 64"))?;
            return mail::Room::open()?.inbox(after).map(|()| true);
        }
        _ => (),
    }
    let (action, dir, jobs) = match &args[..] {
        [cmd, dir] if cmd == "run" || cmd == "plan" => (cmd, dir, 2),
        [cmd, flag, n, dir] if cmd == "run" && flag == "--jobs" => {
            let jobs = n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=16).contains(n))
                .ok_or_else(|| io::Error::other("--jobs must be 1..16"))?;
            (cmd, dir, jobs)
        }
        _ => return Err(io::Error::other(HELP)),
    };
    let mut tasks =
        plan::load(Path::new(dir)).map_err(|e| io::Error::other(format!("plan {dir}: {e}")))?;
    native::apply_routes(&mut tasks)?;
    if action == "run" {
        guard()?;
        return run(&Plan::new(tasks, jobs)?, &[]);
    }
    let base = if jj::checkout().is_ok_and(|(_, jj)| jj) {
        "@-"
    } else {
        "HEAD"
    };
    for task in &tasks {
        let deps = task
            .dependencies()
            .map(|p| tasks[p].name.as_str())
            .collect::<Vec<_>>();
        println!(
            "{} -> {}",
            if deps.is_empty() {
                base.to_owned()
            } else {
                deps.join(" + ")
            },
            task.name
        );
        if task.route.model.is_some() || task.inputs.len() > 1 {
            eprintln!(
                "{}: {:?} / {} / {}",
                task.name,
                task.inputs,
                task.route
                    .model
                    .as_deref()
                    .unwrap_or("default (unverified)"),
                task.route.effort.as_deref().unwrap_or("default")
            );
        }
    }
    Ok(true)
}

fn main() -> ExitCode {
    match cli() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("freehand-tree: {e}");
            ExitCode::FAILURE
        }
    }
}

fn complete(task: &Task, slot: &Slot, result: io::Result<String>) -> io::Result<State> {
    Ok(match result {
        Ok(oid) => {
            slot.status(&format!("done {oid}"))?;
            eprintln!("done    {} {oid}", task.name);
            State::Done(oid)
        }
        Err(error) => {
            slot.status(&format!("failed: {error}"))?;
            eprintln!("failed  {}: {error}", task.name);
            State::Failed
        }
    })
}
