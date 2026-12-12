# Freehand Desktop · Windows

`freehand-desktop.exe` is a Rust (Tao + Wry) host for the installed Freehand Web UI. It uses Edge WebView2; no separate browser tab or copied UI bundle.

**Windows 11 x64:** [Download Setup](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.7.1-rc.2/Freehand-Desktop-Setup.exe) · [Installer details](setup/README.md). Setup provisions a private runtime before launching. The manual build below also supports the existing uv installation when there is no private runtime.

## Build and install manually

Needs Windows 10/11 with WebView2 Runtime, Rust MSVC and Windows SDK, WSL distro `Ubuntu`, Freehand 0.1.5 installed via uv (`~/.local/share/uv/tools/freehand-ai`) with the adjacent freehand-tree 0.7 Swarm + Media adapter installed. Keep the Windows build outside the Linux worktree; copy Cargo.toml, Cargo.lock, build.rs, src/, assets/ and install.ps1 to a Windows folder. In Windows PowerShell there:

```powershell
cargo test --locked --release
cargo clippy --locked --release -- -D warnings
cargo build --locked --release
.\install.ps1
```

Open **Freehand Desktop** from Start or Desktop. The optional first argument is a Freehand session ID. The host asks the official WSL daemon to reuse or start the service, checks Swarm + Media assets, and never relies on a fixed port. WSL localhost forwarding must be enabled. An outdated service doing work is not interrupted. After upgrading the Python package reinstall the matching adapter before launching.

The WebView2 profile lives under `%LOCALAPPDATA%\FreehandDesktop\WebView2`. Use Settings → Appearance in Freehand for the shared theme. The launcher passes the local token over a private pipe and sets session storage for the Freehand page only. It does not put the token into shortcuts, navigation URLs, command-line arguments or logs. The folder chooser maps local drives using `wslpath`; use `\\wsl.localhost\Ubuntu\home\...` to select WSL projects. Project trust and command execution still belong to Freehand. External HTTP(S) links opening a new window go to the default browser. Closing the Windows window does not cancel backend jobs.

The icon files are derived from FreeHand 0.1.5; see [the upstream license](../LICENSE.FreeHand). The JS and CSS served to the app come directly from that installation, including the local Swarm and Media additions.


### Windows notifications and usage (RC 2)

With the app open, **Settings → General → Notifications → When a reply is ready** controls desktop completion notices. Desktop defaults to on unless a specific preference was set. A background reply uses a Windows notification with no message text. With the window in focus the app shows an in-app notice instead. Windows permissions and Do Not Disturb still apply.

Under the composer, **Context** is the input of the last measured model request, not cumulative usage or the unsent draft. **Quota** is remaining subscription allowance, not context or cost. For ChatGPT this comes from the account signed into Codex CLI; check that it is the intended account. Hover for reset times or click to open settings. Unsupported services show a dash. No login tokens are sent to the page by this feature.
