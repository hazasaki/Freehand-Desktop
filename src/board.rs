//! Read-only projection of one run. Freehand's existing sandboxed preview owns the window.
use crate::{Slot, Task};
use std::{
    collections::BTreeMap,
    env,
    fmt::Write as _,
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const RECENT: usize = 80;
const CSS: &str = include_str!("board.css");
fn esc(s: &str) -> String {
    s.replace(
        |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t'),
        "�",
    )
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
    .replace('\'', "&#39;")
}
pub fn handle(name: &str) -> String {
    if name == "@all" || name == "@coordinator" {
        name.into()
    } else {
        format!("@freehand-{name}")
    }
}
fn epoch(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn clock(time: SystemTime) -> String {
    let t = epoch(time) % 86400;
    format!("{:02}:{:02}:{:02} UTC", t / 3600, t / 60 % 60, t % 60)
}

pub struct Post {
    pub time: SystemTime,
    pub number: u8,
    pub from: String,
    pub to: String,
    pub text: String,
}
// Only numbered, finalized mailbox entries; never include drafts, prompts, tool logs or transcripts.
pub fn posts(members: &BTreeMap<String, PathBuf>, run: &Path) -> io::Result<Vec<Post>> {
    let mut out = Vec::new();
    for (to, dir) in members
        .iter()
        .map(|(n, p)| (n.as_str(), p.join("inbox")))
        .chain([
            ("@all", run.join("broadcast")),
            ("@coordinator", run.join("coordinator/inbox")),
        ])
    {
        for e in fs::read_dir(dir)? {
            let e = e?;
            let Ok(number) = e.file_name().to_string_lossy().parse::<u8>() else {
                continue;
            };
            if !(1..=crate::mail::LIMIT).contains(&number) || !e.file_type()?.is_file() {
                continue;
            }
            let meta = e.metadata()?;
            if meta.len() > 16384 {
                continue;
            }
            let s = fs::read_to_string(e.path())?;
            let Some((from, body)) = s.split_once('\n') else {
                continue;
            };
            let Some(from) = from.strip_prefix("from ") else {
                continue;
            };
            out.push(Post {
                time: meta.modified()?,
                number,
                from: from.into(),
                to: to.into(),
                text: body.trim_end().into(),
            });
        }
    }
    out.sort_by(|a, b| (a.time, &a.to, a.number).cmp(&(b.time, &b.to, b.number)));
    Ok(out)
}

pub struct Board {
    dir: PathBuf,
    run: PathBuf,
    title: String,
    members: BTreeMap<String, PathBuf>,
    seen: Vec<(String, SystemTime)>,
}
impl Board {
    pub fn new(run: &Path, id: &str, tasks: &[Task], slots: &[Slot]) -> io::Result<Self> {
        let parent = if let Some(s) = env::var_os("FREEHAND_SESSION") {
            PathBuf::from(s).canonicalize()?
        } else {
            run.to_owned()
        };
        let dir = parent.join(format!("swarm-{id}"));
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let members = tasks
            .iter()
            .zip(slots)
            .map(|(t, s)| (t.name.clone(), s.dir.clone()))
            .collect();
        let (repo, _) = crate::jj::checkout()?;
        let title = Path::new(&repo)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Ok(Self {
            dir,
            run: run.into(),
            title,
            members,
            seen: Vec::new(),
        })
    }
    pub fn path(&self) -> PathBuf {
        self.dir.join("board.html")
    }
    fn native_snapshot(
        &self,
        tasks: &[Task],
        stamp: &[(String, SystemTime)],
        posts: &[Post],
        finished: bool,
    ) -> io::Result<()> {
        use serde_json::json;
        let limits = crate::native::read::<serde_json::Value>(&self.run.join("limits.json"), 4096)?;
        let roster:Vec<_>=tasks.iter().zip(stamp).map(|(t,(state,_))|{
            let dir=&self.members[&t.name];
            let status=state.split_whitespace().next().unwrap_or("").trim_end_matches(':');
            let get=|name:&str|crate::native::read::<serde_json::Value>(&dir.join(name),4096).ok().flatten();
            json!({"task":t.name,"id":handle(&t.name),"parent":t.parent.map(|n|handle(&tasks[n].name)),
                "status":status,"detail":state.trim().split_once(' ').map(|(_,v)|v.chars().take(320).collect::<String>()),
                "brief":t.prompt.chars().take(800).collect::<String>(),"route":t.route,"inputs":t.inputs,"dependencies":t.dependencies().map(|p|&tasks[p].name).collect::<Vec<_>>(),"usage":get("usage.json"),
                "started":get("started"),"ended":get("ended"),"reused":dir.join("reused").exists()})
        }).collect();
        let id = self.run.file_name().unwrap_or_default().to_string_lossy();
        let start = id
            .split('-')
            .next()
            .and_then(|v| v.parse::<u128>().ok())
            .unwrap_or(0)
            / 1_000_000_000;
        let total = tasks.len() + posts.len();
        let first = total.saturating_sub(512);
        let briefs=tasks.iter().enumerate().map(|(n,t)|json!({"number":n+1,"at":start,"from":"@coordinator","to":handle(&t.name),"body":t.prompt.chars().take(800).collect::<String>(),"kind":"assignment"}));
        let messages=posts.iter().enumerate().skip(first.saturating_sub(tasks.len())).map(|(n,p)|json!({"number":tasks.len()+n+1,"at":epoch(p.time),"from":handle(&p.from),"to":handle(&p.to),"body":p.text,"kind":"message","read":self.members.get(&p.to).map(|dir|dir.join(format!("inbox/read-{}",p.number)).exists())}));
        let feed: Vec<_> = briefs.skip(first).chain(messages).collect();
        let verdict = if let Some(slot) = self.members.get("verifier") {
            if finished
                && stamp
                    .iter()
                    .take(tasks.len())
                    .all(|(status, _)| status.starts_with("done "))
            {
                crate::verify::outcome(slot)?
            } else {
                json!({"result":"not_verified"})
            }
        } else {
            json!({"result":"not_requested"})
        };
        crate::native::put(
            &self
                .dir
                .parent()
                .unwrap()
                .join(format!("swarm-run-{id}.json")),
            &json!({"id":id,"limits":limits,"title":self.title,"finished":finished,"verdict":verdict,"updated":epoch(SystemTime::now()),"members":roster,"graph":crate::graph::scene(tasks,&feed),"posts":feed,"total":total}),
        )
    }
    pub fn render(&mut self, tasks: &[Task], finished: bool) -> io::Result<()> {
        let mut stamp = Vec::new();
        for task in tasks {
            let p = &self.members[&task.name];
            stamp.push((
                fs::read_to_string(p.join("status"))?,
                fs::metadata(p.join("inbox"))?.modified()?,
            ));
        }
        stamp.push((
            finished.to_string(),
            fs::metadata(self.run.join("broadcast"))?.modified()?,
        ));
        stamp.push((
            String::new(),
            fs::metadata(self.run.join("coordinator/inbox"))?.modified()?,
        ));
        let id = self.run.file_name().unwrap_or_default().to_string_lossy();
        let pulse = self
            .dir
            .parent()
            .unwrap()
            .join(format!("swarm-run-{id}.pulse"));
        if !finished {
            fs::write(&pulse, epoch(SystemTime::now()).to_string())?;
        }
        if self.seen == stamp {
            return Ok(());
        }
        let posts = posts(&self.members, &self.run)?;
        self.native_snapshot(tasks, &stamp, &posts, finished)?;
        let (members, active) = member_view(tasks, &stamp);
        let (feed, edges) = post_views(&posts, tasks);
        for (file, label, body) in [
            ("members", "Members", members),
            ("graph", "Graph", edges),
            ("board", "Board", feed),
        ] {
            for paused in [false, true] {
                let suffix = if paused { "-paused" } else { "" };
                let live = if finished {
                    "Finished"
                } else if paused {
                    "Display paused"
                } else {
                    "Live"
                };
                let refresh = if finished || paused {
                    ""
                } else {
                    "<meta http-equiv='refresh' content='3'>"
                };
                let mut nav = String::new();
                for (f, l) in [
                    ("board", "Board"),
                    ("members", "Members"),
                    ("graph", "Graph"),
                ] {
                    write!(
                        nav,
                        "<a href='{f}{suffix}.html' {}>{l}</a>",
                        if f == file { "aria-current='page'" } else { "" }
                    )
                    .unwrap();
                }
                if !finished {
                    let (goto, action) = if paused {
                        ("", "Resume live view")
                    } else {
                        ("-paused", "Pause")
                    };
                    write!(nav, "<a href='{file}{goto}.html'>{action}</a>").unwrap();
                }
                let html = format!(
                    "<!doctype html><html lang='en'><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'>{refresh}<title>{label} · Freehand Swarm</title><style>{CSS}</style><main><div class='over'>FREEHAND / SWARM <span>{live}</span></div><h1>{}</h1><small>Run {}</small><p class='summary'>{active} running · workers: {} · posts: {}</p><nav aria-label='Swarm views'>{nav}</nav><h2>{label}</h2>{body}</main></html>",
                    esc(&self.title),
                    esc(&self.run.file_name().unwrap_or_default().to_string_lossy()),
                    tasks.len(),
                    posts.len()
                );
                let tmp = self.dir.join(".rendering");
                fs::write(&tmp, html)?;
                fs::rename(tmp, self.dir.join(format!("{file}{suffix}.html")))?;
            }
        }
        self.seen = stamp;
        Ok(())
    }
}

fn member_view(tasks: &[Task], stamp: &[(String, SystemTime)]) -> (String, usize) {
    let mut members = String::from(
        "<article><b>@coordinator</b><p>Assigns tasks and summarizes results in the main conversation.</p></article>",
    );
    let mut active = 0;
    for (t, (status, _)) in tasks.iter().zip(stamp) {
        let code = status.split([' ', ':', '\n']).next().unwrap_or("");
        let label = match code {
            "running" => {
                active += 1;
                "Running"
            }
            "pending" => "Pending",
            "paused" => "Paused",
            "sleeping" => "Sleeping",
            "failed" => "Failed",
            "blocked" => "Blocked",
            "done" => "Done",
            _ => "Unknown",
        };
        let h = esc(&handle(&t.name));
        let brief = esc(&t.prompt.chars().take(600).collect::<String>());
        let role = if t.name.rsplit('/').next() == Some("verifier") {
            "Verification"
        } else {
            "Worker"
        };
        write!(members,"<article><header><b>{h}</b><span class='badge {}'>{label}</span></header><small>{role}</small><p>{brief}</p>",esc(code)).unwrap();
        if let Some(i) = t.parent {
            write!(
                members,
                "<small>Depends on {}</small>",
                esc(&handle(&tasks[i].name))
            )
            .unwrap();
        }
        members.push_str("</article>");
    }
    (members, active)
}

fn post_views(posts: &[Post], tasks: &[Task]) -> (String, String) {
    let mut feed = String::new();
    let mut graph = BTreeMap::<(&str, &str), usize>::new();
    for post in posts {
        *graph.entry((&post.from, &post.to)).or_default() += 1;
    }
    for (i, p) in posts.iter().enumerate().rev().take(RECENT) {
        write!(feed,"<article><small>#{:03} · {}</small><header><b>{}</b><span aria-label='sent to'>→</span><b>{}</b></header><p>{}</p></article>",i+1,clock(p.time),esc(&handle(&p.from)),esc(&handle(&p.to)),esc(&p.text)).unwrap();
    }
    if feed.is_empty() {
        feed.push_str(
            "<p class='empty'>Messages will appear here when workers post to the board.</p>",
        );
    }
    let mut edges = String::from("<h2>Message flow</h2>");
    if graph.is_empty() {
        edges.push_str("<p class='empty'>No messages yet.</p>");
    }
    for ((a, b), count) in graph {
        write!(edges,"<article><header><b>{}</b> → <b>{}</b> <span class='badge'>{count} tin</span></header></article>",esc(&handle(a)),esc(&handle(b))).unwrap();
    }
    edges.push_str("<h2>Phân công</h2>");
    for t in tasks {
        let parent = t
            .parent
            .map_or_else(|| "@coordinator".into(), |i| handle(&tasks[i].name));
        write!(
            edges,
            "<p class='edge'>{} → <b>{}</b></p>",
            esc(&parent),
            esc(&handle(&t.name))
        )
        .unwrap();
    }
    (feed, edges)
}
