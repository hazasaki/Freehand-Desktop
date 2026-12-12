//! Explicit limits. No extra model calls or model upgrades unless the owner opts in.
use crate::{
    Task,
    native::{self, Route},
};
use serde::{Deserialize, Serialize};
use std::{io, path::Path};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub models: Vec<crate::router::Profile>,
    pub slots: usize,
    pub seconds: u64,
    pub tokens: u64,
    pub repairs: u8,
    pub light: Route,
    pub deep: Route,
}
impl Policy {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let policy: Self = native::read(&dir.join("swarm-policy.json"), 4096)?.unwrap_or_default();
        policy.validate()?;
        Ok(policy)
    }
    pub fn validate(&self) -> io::Result<()> {
        if self.slots > 16
            || self.seconds > 86400
            || self.repairs > 3
            || self.tokens > 1_000_000_000
        {
            return Err(io::Error::other(
                "Limits: 16 slots, 86400 seconds, 3 repairs, 1 billion tokens",
            ));
        }
        crate::router::validate(&self.models)?;
        self.light.validate()?;
        self.deep.validate()
    }
    pub fn route(&self, t: &mut Task) {
        let role = t.name.rsplit('/').next().unwrap_or("");
        let class = match role {
            "verifier" | "architect" | "repair" | "core" | "review" => &self.deep,
            "docs" | "smoke" | "lint" | "format" | "summary" => &self.light,
            _ => return,
        };
        if t.route.model.is_none() {
            let mut route = class.clone();
            route.overlay(&t.route);
            t.route = route;
        }
    }
}
