//! A capability is a routing constraint, not permission to upload a file.
use crate::{Task, native::Route};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "lowercase")]
pub enum Input {
    Text,
    Image,
    Audio,
    Video,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub model: String,
    pub inputs: BTreeSet<Input>,
}

pub fn validate(pool: &[Profile]) -> io::Result<()> {
    let mut ids = BTreeSet::new();
    for p in pool {
        Route {
            model: Some(p.model.clone()),
            effort: None,
        }
        .validate()?;
        if !p.inputs.contains(&Input::Text) || !ids.insert(&p.model) || pool.len() > 12 {
            return Err(io::Error::other(
                "Choose up to 12 unique text-capable models",
            ));
        }
    }
    Ok(())
}

pub fn detect(prompt: &str) -> BTreeSet<Input> {
    let mut inputs = BTreeSet::from([Input::Text]);
    for word in prompt.split(|c: char| c.is_whitespace() || "`\"'()[]{}<>,;!?".contains(c)) {
        let Some((name, ext)) = word.trim_end_matches(['.', ':']).rsplit_once('.') else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        inputs.insert(match ext.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif" | "bmp" | "heic" => Input::Image,
            "mp4" | "webm" | "mkv" | "avi" | "mov" | "3gp" | "ogv" | "m4v" => Input::Video,
            "wav" | "ogg" | "oga" | "aac" | "opus" | "mp3" | "m4a" | "weba" | "flac" => {
                Input::Audio
            }
            _ => continue,
        });
    }
    inputs
}

pub fn select(t: &mut Task, pool: &[Profile], pinned: bool) -> io::Result<()> {
    if pool.is_empty() {
        if t.required.is_empty() || t.required.iter().all(|i| *i == Input::Text) {
            return Ok(());
        }
        return Err(io::Error::other(format!(
            "{}: configure Smart router for {:?}",
            t.name, t.required
        )));
    }
    let fits = |p: &&Profile| t.inputs.is_subset(&p.inputs);
    let selected = pool
        .iter()
        .filter(fits)
        .find(|p| Some(&p.model) == t.route.model.as_ref())
        .or_else(|| if pinned { None } else { pool.iter().find(fits) })
        .ok_or_else(|| {
            io::Error::other(format!(
                "{}: no approved match for {:?} ({})",
                t.name,
                t.inputs,
                t.route.model.as_deref().unwrap_or("auto")
            ))
        })?;
    t.route.model = Some(selected.model.clone());
    Ok(())
}
