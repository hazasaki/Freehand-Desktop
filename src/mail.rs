use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

pub const LIMIT: u8 = 64;
pub struct Room {
    me: String,
    run: PathBuf,
    members: BTreeMap<String, PathBuf>,
}

impl Room {
    pub fn open() -> io::Result<Self> {
        let outside = || io::Error::other("run this command inside an assigned swarm worktree");
        let (tree, _) = crate::jj::checkout()?;
        let slot = tree.parent().ok_or_else(outside)?;
        let run = slot.parent().ok_or_else(outside)?;
        if tree.file_name().is_none_or(|s| s != "tree")
            || run.parent() != Some(crate::state_root()?.canonicalize()?.as_path())
        {
            return Err(outside());
        }
        let members = Self::roster(run)?;
        let me = members
            .iter()
            .find(|(_, p)| p.as_path() == slot)
            .map(|(n, _)| n.clone())
            .ok_or_else(outside)?;
        Ok(Self {
            me,
            run: run.into(),
            members,
        })
    }
    pub fn sleep(&self, s: u64) -> io::Result<()> {
        crate::lifecycle::sleep(&self.members[&self.me], s)
    }
    pub fn coordinator(id: &str) -> io::Result<Self> {
        Self::owner(
            id,
            Path::new(
                &std::env::var_os("FREEHAND_SESSION")
                    .ok_or_else(|| io::Error::other("coordinator session required"))?,
            ),
        )
    }
    pub fn owner(id: &str, session: &Path) -> io::Result<Self> {
        let denied = || io::Error::other("not the coordinator session for this run");
        if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
            return Err(denied());
        }
        let run = crate::state_root()?.join(id);
        let session = session.canonicalize()?;
        if fs::read(run.join("owner"))? != session.as_os_str().as_encoded_bytes() {
            return Err(denied());
        }
        Ok(Self {
            me: "@coordinator".into(),
            members: Self::roster(&run)?,
            run,
        })
    }
    fn roster(run: &Path) -> io::Result<BTreeMap<String, PathBuf>> {
        let mut members = BTreeMap::new();

        for line in fs::read_to_string(run.join("tasks.tsv"))?.lines().skip(1) {
            let fields: Vec<_> = line.split('\t').collect();
            let [name, _, key] = fields.as_slice() else {
                return Err(io::Error::other("invalid swarm roster"));
            };
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err(io::Error::other("invalid swarm directory"));
            }
            let path = run.join(key);

            members.insert((*name).to_owned(), path);
        }
        Ok(members)
    }

    pub fn verifier_dir(&self) -> io::Result<&Path> {
        if self.me != "verifier" {
            return Err(io::Error::other(
                "only the top-level verifier can record a verdict",
            ));
        }
        Ok(&self.members[&self.me])
    }
    pub fn peers(&self) -> io::Result<()> {
        for (name, path) in &self.members {
            let status = fs::read_to_string(path.join("status"))?;
            println!(
                "{name}\t{}{}",
                status.lines().next().unwrap_or("unknown"),
                if name == &self.me { "\t(self)" } else { "" }
            );
        }
        Ok(())
    }

    pub fn board(&self) -> io::Result<()> {
        let posts = crate::board::posts(&self.members, &self.run)?;
        for p in &posts[posts.len().saturating_sub(32)..] {
            println!(
                "{} → {}: {}",
                crate::board::handle(&p.from),
                crate::board::handle(&p.to),
                p.text
            );
        }
        Ok(())
    }

    pub fn control(&self, to: &str, op: &str) -> io::Result<()> {
        let dir = self
            .members
            .get(to)
            .ok_or_else(|| io::Error::other("unknown task"))?;
        crate::lifecycle::request(dir, op)
    }
    pub fn send(&self, to: &str) -> io::Result<()> {
        let mut body = String::new();
        io::stdin().take(4097).read_to_string(&mut body)?;
        let id = self.post(to, &body)?;
        println!(
            "queued {} #{}",
            to.strip_prefix("@freehand-").unwrap_or(to),
            id
        );
        Ok(())
    }
    pub fn post(&self, to: &str, body: &str) -> io::Result<u8> {
        let to = to.strip_prefix("@freehand-").unwrap_or(to);
        let dir = if to == "@coordinator" {
            self.run.join("coordinator/inbox")
        } else if to == "@all" {
            self.run.join("broadcast")
        } else {
            self.members
                .get(to)
                .ok_or_else(|| io::Error::other("unknown recipient; see peers"))?
                .join("inbox")
        };

        if body.trim().is_empty()
            || body.len() > 4096
            || body
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
        {
            return Err(io::Error::other(
                "expected 1..4096 bytes of UTF-8 message text",
            ));
        }
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();

        let draft = dir.join(format!(".draft-{timestamp}-{}", process::id()));
        let mut file = fs::File::create_new(&draft)?;
        let result = (|| {
            writeln!(file, "from {}\n{}", self.me, body.trim_end())?;
            // Publish fully written bytes without overwriting a concurrent sender's slot.
            for id in 1..=LIMIT {
                match fs::hard_link(&draft, dir.join(id.to_string())) {
                    Ok(()) => {
                        return Ok(id);
                    }
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                    Err(e) => return Err(e),
                }
            }
            Err(io::Error::other("recipient inbox is full"))
        })();
        fs::remove_file(draft)?;
        result
    }

    pub fn inbox(&self, after: u8) -> io::Result<()> {
        let dir = self.members[&self.me].join("inbox");
        for id in after + 1..=LIMIT.min(after + 8) {
            match fs::read_to_string(dir.join(id.to_string())) {
                Ok(text) => {
                    print!("#{id} {text}");
                    if let Err(e) = fs::File::create_new(dir.join(format!("read-{id}")))
                        && e.kind() != io::ErrorKind::AlreadyExists
                    {
                        return Err(e);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
