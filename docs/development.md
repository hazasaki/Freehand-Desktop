# Build from source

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

## Web, Swarm skill and Desktop

Close idle FreeHand windows and finish active jobs before switching versions. Review `integration/install.py` before running it. It patches the installed **uv tool** under your user account and creates backups in `~/.local/state/freehand-tree-backups/`. Do not run with sudo. Keep the installed paths to `freehand-tree` and `jj` stable. A FreeHand upgrade can remove the patch.

```bash
python3 integration/install.py
skill="${FREEHAND_HOME:-$HOME/.freehand}/skills/swarm/SKILL.md"
if [ ! -e "$skill" ]; then install -Dm644 skills/swarm/SKILL.md "$skill"; fi
freehand web
```

Configure your own model in FreeHand. In a new conversation open **Swarm** next to Files, or ask FreeHand to use the `swarm` skill. `freehand-tree doctor` checks the local Web assets; look for `Swarm=true Media=true Controls=true Jujutsu=true` on the server you're using. A browser reload does not replace an older backend. For the Windows app, follow [the MSVC build instructions](../desktop/README.md) after installing this adapter in WSL.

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

A nested `api/tests/task.md` waits for `api`. A top-level `verifier/task.md` runs on an isolated integration snapshot. Its brief should include concrete checks. The verifier submits evidence with `printf '%s' 'checks and results' | freehand-tree verdict pass` (or `fail`). A completed process isn't a passing review. No automatic merge into your main checkout or push. See [the worker protocol](../skills/swarm/SKILL.md) for messages, repair and recovery.

Swarm uses `@-` in `.jj` projects (including colocated Git repos), otherwise `HEAD`. Uncommitted source edits aren't handed to workers. Use `jj status` and `jj diff` before committing a whole working change. The optional **Git → … → Use Jujutsu** action requires a clean, trusted main checkout and keeps `.git`.

## Safety and limitations

- **Workspaces are not security sandboxes.** Agents run commands with your OS permissions. Use trusted projects and tasks. Keep the FreeHand service on loopback. All messages are visible to the run. Don't put secrets in briefs, screenshots, logs or issues.
- A token budget is a soft gate between workers, not a hard billing cap. Automatic repair is off by default. Pause may not suspend detached tools or in-flight requests. Stop does not erase unfinished work.
- Select a video or audio link in chat or a media file in **Files** to play it in the sidebar. Playback streams byte ranges using a renewable, session- and file-specific ticket. It does not copy workspace files into the chat. Codec support depends on WebView2 or your browser; try H.264/AAC MP4 or WebM. Use **File actions → Open with default app** for other codecs, or **Show in folder**. On WSL these actions use Windows file associations and Explorer.
- **Settings → Usage → By model** refreshes every 10 seconds while visible. The model and date come from each recorded call, not the last model selected. The Tokens view includes input and output, including cached input; Cost shows only known prices. Session summaries are used for missing or incomplete journals. These are local estimates, not subscription charges.
- Local run data lives under `${XDG_STATE_HOME:-~/.local/state}/freehand-tree`. Review pending changes and preserve wanted commits before removing workspaces. Uploaded media is stored in the FreeHand session folder, up to 2 GiB per file. A local file path does not imply a model can understand the file.

## Verify or uninstall

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
python3 tests/freehand_smoke.py "$(command -v freehand-tree)"
TEST_JJ=1 python3 tests/freehand_smoke.py "$(command -v freehand-tree)"
"$(uv tool dir)/freehand-ai/bin/python" tests/media_web.py
"$(uv tool dir)/freehand-ai/bin/python" tests/model_usage.py
```

The smoke tests run two FreeHand sessions against a local simulated provider. The media test requires the adapter. To remove the adapter, finish active jobs and reinstall a clean upstream package (`uv tool install --force 'freehand-ai==0.1.5'`). Remove only the Swarm skill you installed, then `cargo uninstall freehand-tree`. Desktop shortcuts and the Windows executable are per-user; remove those separately. Do not delete your FreeHand sessions or workspaces as part of uninstalling.

## Desktop 0.8 and upstream updates

Desktop and FreeHand have independent versions. The current adapter targets `freehand-ai==0.1.5`. Desktop's optional update check looks only for newer stable `vMAJOR.MINOR.PATCH` GitHub releases in `hazasaki/Freehand-Desktop`. It requires an exact installer asset and GitHub's SHA-256 digest. The user approves before downloading and starting Setup; this is not a publisher signature. No unattended replacement of FreeHand, credentials or running jobs occurs.

For a new upstream release, update the pinned Python requirements with hashes in an isolated environment. Review the adapter anchors before changing its version guard. Run `desktop/setup/stage.sh` on a disposable upstream installation, plus both provider-loopback smoke tests and browser checks. Keep the old runtime until the new one is verified. Running `freehand update` against a patched uv installation is not an upgrade path for Desktop.

**Studio** lists changed files from the current checkpoint and up to 500 recent audio/video uploads for this session. Filter by type, preview or use the existing file menu. **Jujutsu → Time Machine** compares recent recorded workspace states against the recorded `@`; snapshot first to include disk changes. Recover creates a sibling folder with a new jj workspace, not an operation-log reset. **Settings → About → Help** includes the optional Windows companion and update controls. Stroke Inky for a reaction, drag to reposition, double-click to focus Desktop or right-click to stay or roam.
