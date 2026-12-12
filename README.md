# Freehand Desktop

[Tiếng Việt](README.vi.md) · [Windows Desktop](desktop/README.md) · [Example tasks](examples/tasks)

## Installation

**[Download Freehand Desktop Setup · Windows 11 x64 (preview)](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.7.1-rc.1/Freehand-Desktop-Setup.exe)** · [Release notes & SHA-256](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.7.1-rc.1)

1. Close Freehand Desktop after finishing work. Run `Freehand-Desktop-Setup.exe` as your normal Windows user and click **Install**. No terminal, Rust, Node.js or Visual Studio needed.
2. If prompted, confirm the installation of Microsoft WebView2, WSL 2, Ubuntu or Ubuntu utilities. If Windows needs a restart, restart and **open the same installer again**. Follow Ubuntu's prompts to choose a Linux user and password if needed. Password input is invisible.
3. Click **Finish**, then sign in or configure your AI provider in FreeHand. No account or API keys are bundled.

This **unsigned online installer** needs internet access and hardware virtualization. Windows may warn about an unknown publisher. Verify the [release checksum](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.7.1-rc.1); do not disable Windows security. Tested with existing WSL 2 Ubuntu, not a factory-fresh PC. [What gets installed / uninstall](desktop/setup/README.md).

## What's included

A Windows desktop app and Rust multi-agent extension for [Microsoft FreeHand](https://github.com/microsoft/FreeHand), **not an official Microsoft release**. Run independent coding agents side by side, let a child task inherit its parent's commit, and verify the combined result before deciding what to merge.

- **Rust CLI** (`freehand-tree` 0.7.0) for Linux/WSL. Each worker gets a separate Jujutsu workspace or Git worktree. The default is two concurrent workers, with a limit of 16 per run and 128 tasks.
- **Web adapter** for `freehand-ai==0.1.5` only. Swarm adds a shared board, worker controls, a replayable communication graph and per-task model/effort settings. The adapter also adds local video/audio attachments and a Jujutsu panel.
- **Windows desktop host** (0.2.0): Rust + WebView2 with the same Web UI served by FreeHand in WSL Ubuntu. It is not a standalone model or a replacement Python backend.

## Build from source

For developers only. Use Linux or Ubuntu in WSL2. Install stable Rust (1.89+), Python 3.10+, [uv](https://docs.astral.sh/uv/), Git 2.38+, Bash, util-linux (`setpriv`), `/bin/kill`, `curl` and `ss` (iproute2). Configure your Git identity for commits. For the full Web adapter also install [Jujutsu](https://docs.jj-vcs.dev/) (tested with `jj` 0.48.0) and Node.js 20+ for JS syntax checks.

```bash
git clone https://github.com/hazasaki/Freehand-Desktop.git
cd Freehand-Desktop
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
# Skip the next line if the same FreeHand version is already installed via uv.
uv tool install 'freehand-ai==0.1.5'
freehand --version
cargo install --locked --path .
freehand-tree plan examples/tasks    # preview only; no model calls
```

### Web, Swarm skill and Desktop

**Các bước cài đặt:** chạy các lệnh trên trong Ubuntu, sau đó chạy phần dưới để thêm panel Swarm. Cài `jj` và Node.js trước khi chạy adapter. Windows Desktop cần thêm bước [build trên Windows](desktop/README.md). Dùng tài khoản model của bạn; không có API key đi kèm.

Close idle FreeHand windows and finish active jobs before switching versions. Review `integration/install.py` before running it. It patches the installed **uv tool** under your user account and creates backups in `~/.local/state/freehand-tree-backups/`. Do not run with sudo. Keep the installed paths to `freehand-tree` and `jj` stable. A FreeHand upgrade can remove the patch.

```bash
python3 integration/install.py
skill="${FREEHAND_HOME:-$HOME/.freehand}/skills/swarm/SKILL.md"
if [ ! -e "$skill" ]; then install -Dm644 skills/swarm/SKILL.md "$skill"; fi
freehand web
```

Configure your own model in FreeHand. In a new conversation open **Swarm** next to Files, or ask FreeHand to use the `swarm` skill. `freehand-tree doctor` checks the local Web assets; look for `Swarm=true Media=true Controls=true Jujutsu=true` on the server you're using. A browser reload does not replace an older backend. For the Windows app, follow [the MSVC build instructions](desktop/README.md) after installing this adapter in WSL.

## Run agents

In a trusted project with a commit, make a plan **outside** the project:

```bash
PLAN=$(mktemp -d)
mkdir -p "$PLAN"/{api,docs}
printf '%s\n' 'Read only: identify the public API and tell docs about it.' > "$PLAN/api/task.md"
printf '%s\n' 'Read only: check whether the README matches the API.' > "$PLAN/docs/task.md"
freehand-tree plan "$PLAN"
# The following starts paid/quota-consuming model calls if configured:
freehand-tree run --jobs 2 "$PLAN"
```

A nested `api/tests/task.md` waits for `api`. A top-level `verifier/task.md` runs on an isolated integration snapshot. Its brief should include concrete checks. The verifier submits evidence with `printf '%s' 'checks and results' | freehand-tree verdict pass` (or `fail`). A completed process isn't a passing review. No automatic merge into your main checkout or push. See [the worker protocol](skills/swarm/SKILL.md) for messages, repair and recovery.

Swarm uses `@-` in `.jj` projects (including colocated Git repos), otherwise `HEAD`. Uncommitted source edits aren't handed to workers. Use `jj status` and `jj diff` before committing a whole working change. The optional **Git → … → Use Jujutsu** action requires a clean, trusted main checkout and keeps `.git`.

## Safety and limitations

- **Workspaces are not security sandboxes.** Agents run commands with your OS permissions. Use trusted projects and tasks. Keep the FreeHand service on loopback. All messages are visible to the run. Don't put secrets in briefs, screenshots, logs or issues.
- A token budget is a soft gate between workers, not a hard billing cap. Automatic repair is off by default. Pause may not suspend detached tools or in-flight requests. Stop does not erase unfinished work.
- Local run data lives under `${XDG_STATE_HOME:-~/.local/state}/freehand-tree`. Review pending changes and preserve wanted commits before removing workspaces. Uploaded media is stored in the FreeHand session folder, up to 2 GiB per file. A local file path does not imply a model can understand the file.

## Verify or uninstall

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
python3 tests/freehand_smoke.py "$(command -v freehand-tree)"
TEST_JJ=1 python3 tests/freehand_smoke.py "$(command -v freehand-tree)"
"$(uv tool dir)/freehand-ai/bin/python" tests/media_web.py
```

The smoke tests run two FreeHand sessions against a local simulated provider. The media test requires the adapter. To remove the adapter, finish active jobs and reinstall a clean upstream package (`uv tool install --force 'freehand-ai==0.1.5'`). Remove only the Swarm skill you installed, then `cargo uninstall freehand-tree`. Desktop shortcuts and the Windows executable are per-user; remove those separately. Do not delete your FreeHand sessions or workspaces as part of uninstalling.

## License

[MIT](LICENSE). The upstream code excerpts used for integration and the desktop icons derived from FreeHand retain [Microsoft's MIT notice](LICENSE.FreeHand). FreeHand itself is installed separately. Names and trademarks belong to their owners.
