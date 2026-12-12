//! Jujutsu uses mutable working-copy commits. Hand off only their immutable parent ids.
use crate::{Slot, worker::git};
use std::{
    env, io,
    path::{Path, PathBuf},
    process::Command,
};

pub fn checkout() -> io::Result<(PathBuf, bool)> {
    let cwd = env::current_dir()?;
    for dir in cwd.ancestors() {
        if dir.join(".jj").try_exists()? {
            let actual = cmd(dir, &["--ignore-working-copy", "workspace", "root"])?;
            if Path::new(&actual).canonicalize()? != dir {
                return Err(io::Error::other("unexpected jj workspace root"));
            }
            return Ok((dir.to_owned(), true));
        }
        if dir.join(".git").try_exists()? {
            break;
        }
    }
    let root = git(&cwd, &["rev-parse", "--show-toplevel"])?;
    Ok((Path::new(&root).canonicalize()?, false))
}

fn cmd(dir: &Path, args: &[&str]) -> io::Result<String> {
    let out = Command::new("jj")
        .args(["--no-pager", "--color", "never"])
        .args(args)
        .current_dir(dir)
        .output()?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() || err.contains("Refused to snapshot") {
        return Err(io::Error::other(format!(
            "jj ({}): {}",
            out.status,
            err.trim()
        )));
    }
    Ok(String::from_utf8(out.stdout)
        .map_err(io::Error::other)?
        .trim_end_matches('\n')
        .to_string())
}
fn revisions(dir: &Path, rev: &str, template: &str) -> io::Result<String> {
    cmd(
        dir,
        &[
            "--ignore-working-copy",
            "log",
            "--no-graph",
            "-r",
            rev,
            "-T",
            template,
        ],
    )
}

pub fn parent(dir: &Path) -> io::Result<String> {
    let id = revisions(dir, "@- & ~conflicts()", r#"commit_id ++ "\n""#)?;
    if !matches!(id.len(), 40 | 64)
        || !id.bytes().all(|b| b.is_ascii_hexdigit())
        || revisions(dir, "@-", r#"commit_id ++ "\n""#)? != id
    {
        return Err(io::Error::other(
            "need one conflict-free jj parent (@-); finish the merge first",
        ));
    }
    Ok(id)
}

pub fn ancestor(dir: &Path, base: &str, head: &str) -> io::Result<()> {
    if revisions(
        dir,
        &format!("{base}:: & {head} & ~conflicts()"),
        "commit_id",
    )? != head
    {
        return Err(io::Error::other(
            "result is not a conflict-free descendant of its base",
        ));
    }
    Ok(())
}

pub fn add(slot: &Slot, parents: &[&str]) -> io::Result<()> {
    let mut args = vec!["workspace", "add", "--no-colocate", "--name", &slot.branch];
    for id in parents {
        args.extend(["-r", *id]);
    }
    let tree = slot.dir.join("tree");
    args.push(
        tree.to_str()
            .ok_or_else(|| io::Error::other("workspace path must be UTF-8"))?,
    );
    cmd(Path::new("."), &args)?;
    Ok(())
}

pub fn integrate(slot: &Slot, inputs: &[&str]) -> io::Result<String> {
    let heads = revisions(
        Path::new("."),
        &format!("heads({})", inputs.join(" | ")),
        r#"commit_id ++ "\n""#,
    )?;
    let parents = heads.lines().collect::<Vec<_>>();
    if parents.is_empty() {
        return Err(io::Error::other("missing integration heads"));
    }
    add(slot, &parents)?;
    let tree = slot.dir.join("tree");
    if revisions(&tree, "@", "conflict")? != "false" {
        return Err(io::Error::other(
            "jj integration conflict; inspect verifier workspace",
        ));
    }
    if parents.len() > 1 {
        cmd(&tree, &["commit", "-m", "Swarm verification snapshot"])?;
    }
    parent(&tree)
}

pub fn finish(slot: &Slot, base: &str) -> io::Result<String> {
    let tree = slot.dir.join("tree");
    let state = cmd(
        &tree,
        &[
            "log",
            "--no-graph",
            "-r",
            "@",
            "-T",
            r#"if(empty && !conflict, working_copies.map(|w| w.name()).join(","))"#,
        ],
    )?;
    if state != slot.branch {
        return Err(io::Error::other(
            "wrong jj workspace, conflicts or uncommitted work; inspect jj status",
        ));
    }
    let head = parent(&tree)?;
    ancestor(&tree, base, &head)?;
    Ok(head)
}
