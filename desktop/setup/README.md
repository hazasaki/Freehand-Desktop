# Windows installer preview

Use the [Windows 11 x64 online installer](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.7.1-rc.2/Freehand-Desktop-Setup.exe) instead of the source ZIP. Run as a **normal Windows user**, not a different administrator. Hardware virtualization and WSL localhost forwarding must be enabled. Requires access to Microsoft, Ubuntu, GitHub and PyPI. The community installer is not signed by Microsoft or the maintainer.

## What changes

- Per-user executable, licenses and uninstaller in `%LOCALAPPDATA%\Programs\Freehand Desktop`. Shortcuts appear on the desktop and Start menu. The Windows app uses Microsoft WebView2. If missing, Setup requests permission to download Microsoft's signed bootstrapper and checks its publisher before running it.
- Setup looks for the WSL 2 distribution named `Ubuntu`. It asks before enabling WSL or adding Ubuntu. Reopen Setup after any requested reboot. Complete Ubuntu's first-user setup if asked. Other distributions are not converted. Use a regular, non-root Linux user with Python 3.10+; Ubuntu 24.04 or newer recommended. If core utilities are missing, Setup asks before using apt as Linux root to install the listed system packages.
- The private Linux backend installs **as the Ubuntu user**. It includes Swarm, Media and Jujutsu. `backend.sh` checks downloaded uv and jj archives by SHA-256; uv checks pinned PyPI wheels. Nothing modifies the user's uv tool, shell profiles, existing skills, AI credentials or Git configuration. Setup adds the Swarm skill when absent and upgrades the unchanged bundled 0.7 skill after saving a copy. Custom skills are preserved. The app shares existing FreeHand history and model settings under `~/.freehand`. This installer does not provision provider credentials or Git/jj identities.
- Repair/update: close the app and run Setup again. Old versioned runtimes stay in `~/.local/share/freehand-desktop` to avoid breaking live processes. Only a successful backend installation switches `current`. If the backend was busy, wait for work and terminals to finish and relaunch the app. Use Windows Settings → Apps → Installed apps → Freehand Desktop → Uninstall to remove the Windows launcher and shortcuts. Like WSL, WebView2, the private Linux runtime, Swarm skill, WebView2 profile, sessions and user projects are **not** removed. For full cleanup, remove only the private runtime directory and the skill Setup installed after checking nothing still uses them. Never delete the entire `~/.freehand` folder as an uninstall step.

## Build from a clean checkout

Use WSL 2 with Linux Rust (target `x86_64-unknown-linux-musl`), binutils, Python 3.10+, uv, Node 20+, jj 0.48, NSIS 3.10, and the Windows MSVC toolchain plus Windows SDK. From the repository root choose a **new** directory on a mounted Windows drive:

```bash
rustup target add x86_64-unknown-linux-musl
out="$(wslpath -u "$(cmd.exe /d /c 'echo %TEMP%' | tr -d '\r')")/freehand-build-$$"
bash desktop/setup/stage.sh "$out"
(cd "$out" && makensis -WX setup.nsi && sha256sum Freehand-Desktop-Setup.exe > SHA256SUMS)
```

The build runs Windows tests and `node --check` on the final patched JavaScript in an isolated upstream install. It packages the generated JavaScript hashes, not a copy of the developer's installed app. The `SMOKE` compile definition is for testing on a provisioned Windows machine only: use a unique alphanumeric identifier and `/S` to isolate test shortcuts, uninstaller registration and Linux HOME. Do not publish that variant.
