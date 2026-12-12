//! Check only the project's stable installer. Never execute release-supplied URLs or shell text.
use serde_json::Value;
use std::{os::windows::process::CommandExt, process::Command};

#[derive(Debug)]
pub struct Release {
    pub tag: String,
    digest: String,
}
fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let mut v = [0; 3];
    for n in &mut v {
        let s = parts.next()?;
        *n = s.parse().ok()?;
        if s != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(v)
}
fn parse(data: &Value) -> Result<Option<Release>, &'static str> {
    let tag = data["tag_name"].as_str().ok_or("Missing tag")?;
    let number = tag
        .strip_prefix('v')
        .and_then(version)
        .ok_or("Expected a stable release")?;
    if data["prerelease"] != false || data["draft"] != false {
        return Err("Not a stable release");
    }
    if number <= version(env!("CARGO_PKG_VERSION")).unwrap() {
        return Ok(None);
    }
    let digest = data["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["name"] == "Freehand-Desktop-Setup.exe"))
        .and_then(|a| a["digest"].as_str())
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Missing installer digest")?;
    Ok(Some(Release {
        tag: tag.into(),
        digest: digest.into(),
    }))
}
fn powershell(script: &str) -> Command {
    let system = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
    );
    let mut cmd = Command::new(system.join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    cmd.creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script]);
    cmd
}
pub fn check() -> Result<Option<Release>, &'static str> {
    let output=powershell(r#"$ErrorActionPreference='Stop'; $r=Invoke-RestMethod -TimeoutSec 15 -Uri 'https://api.github.com/repos/hazasaki/Freehand-Desktop/releases/latest'; $r | Select-Object tag_name,draft,prerelease,assets | ConvertTo-Json -Depth 5 -Compress"#)
        .output().map_err(|_|"Could not start the release check.")?;
    if !output.status.success() {
        return Err("No stable release available or GitHub is unreachable.");
    }
    parse(&serde_json::from_slice(&output.stdout).map_err(|_| "Unexpected GitHub response")?)
}
impl Release {
    pub fn install(&self) -> bool {
        powershell(r#"$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'
        $file=Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()+'.exe')
        try {
            Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 -Uri ('https://github.com/hazasaki/Freehand-Desktop/releases/download/'+$env:FH_TAG+'/Freehand-Desktop-Setup.exe') -OutFile $file
            if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $env:FH_HASH) {throw 'Invalid installer'}
            Start-Process -FilePath $file
        } catch { Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue; exit 1 }"#)
        .env("FH_TAG",&self.tag).env("FH_HASH",&self.digest).status().is_ok_and(|s|s.success())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_only() {
        let mut v = serde_json::json!({"tag_name":"v99.0.0","prerelease":false,"draft":false,"assets":[{"name":"Freehand-Desktop-Setup.exe","digest":format!("sha256:{}","a".repeat(64))}]});
        assert!(parse(&v).unwrap().is_some());
        v["assets"][0]["digest"] = "sha256:invalid".into();
        assert!(parse(&v).is_err());
        v["tag_name"] = "v0.1.0".into();
        assert!(parse(&v).unwrap().is_none());
        for tag in ["v2.0.1-rc.1", "v3.0.1/other", "v+1.0.0"] {
            v["tag_name"] = tag.into();
            assert!(parse(&v).is_err());
        }
    }
}
