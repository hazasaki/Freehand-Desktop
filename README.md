<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/header-dark.svg">
    <img src="docs/assets/header-light.svg" alt="Freehand Desktop · Community build for Windows" width="640">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.8.0/Freehand-Desktop-Setup.exe"><img alt="Download: Windows 11 x64" src="https://img.shields.io/badge/Download-Windows_11_x64-FF8A2A?style=for-the-badge&amp;labelColor=0B0B0C"></a>
  <a href="https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.8.0"><img alt="Stable: 0.8.0" src="https://img.shields.io/badge/Stable-0.8.0-FF465B?style=for-the-badge&amp;labelColor=0B0B0C"></a>
  <a href="https://github.com/microsoft/FreeHand"><img alt="Upstream: FreeHand" src="https://img.shields.io/badge/Upstream-FreeHand-AA41D5?style=for-the-badge&amp;labelColor=0B0B0C"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-3A78FF?style=for-the-badge&amp;labelColor=0B0B0C"></a>
</p>

# Freehand Desktop

**Run coding agents side by side on Windows.** Give each worker a separate checkout, follow their messages in the chat, and review the combined changes before you merge.

This is a community desktop app built on [Microsoft FreeHand](https://github.com/microsoft/FreeHand), not an official Microsoft release. The Rust app hosts FreeHand’s interface in WebView2 and runs the agent backend in Ubuntu on WSL 2.

**[Download Setup for Windows 11 x64](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.8.0/Freehand-Desktop-Setup.exe)** · [Install](#install) · [Quick start](#quick-start) · [Swarm](#swarm) · [Security](#security) · [Build from source](docs/development.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/desktop-dark.png">
    <img src="docs/assets/desktop-light.png" alt="Freehand Desktop with a conversation on the left and a live graph of Swarm messages on the right" width="100%">
  </picture>
  <br><sub>Freehand Desktop 0.8.0 in a local demo session. The conversation and worker tasks are illustrative.</sub>
</p>

## News

- **[0.8.0](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.8.0)** — [Swarm 2 and Smart router](docs/swarm-web.md#swarm-2--source-build-08), [Time Machine, Artifacts Studio, Windows companion and opt-in updates](docs/development.md#desktop-08-and-upstream-updates).
- **[0.7.1 RC2](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.7.1-rc.2)** — Get a Windows notification when a reply is ready. Check context usage and remaining subscription quota below the composer.
- **[0.7.1 RC1](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.7.1-rc.1)** — The Windows installer sets up a private FreeHand runtime. No compiler or terminal required.

## Install

You need **Windows 11 x64**, internet access, hardware virtualization and your own model provider. The installer is **not digitally signed**. Check the [SHA-256 checksum](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.8.0/SHA256SUMS) before running it. Do not disable Windows security.

1. Finish active jobs and close any older Desktop windows. Run **[Freehand-Desktop-Setup.exe](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.8.0/Freehand-Desktop-Setup.exe)** as your normal Windows user and click **Install**.
2. Approve WebView2, WSL 2 or Ubuntu setup if prompted. If Windows needs a restart, **reopen the same installer** afterwards. Choose a Linux username and password if Ubuntu asks.
3. Click **Finish**, then sign in or connect your model provider. No API keys or subscription are included.

Tested with Ubuntu already installed on WSL 2. The full reboot sequence on a fresh Windows machine is still unverified. [Installation details, updates and removal](desktop/setup/README.md).

## Quick start

Open a trusted project with at least one commit. Try this in a new conversation:

> Use Swarm with two read-only workers. Ask one to map the public API and the other to check the README examples against it. Have them share any mismatches and report the files and lines to review. Do not edit files.

Open **Swarm → Board** to see the exchange. Each worker can use your provider quota. For a local preview without model calls, see the [CLI example](docs/development.md#run-agents).

## Swarm

<p align="center">
  <img src="docs/assets/swarm.webp" width="510" alt="Animated message paths connecting the coordinator to three workers, a verifier and the team channel">
</p>

**Graph** shows who sent each message. Thicker arrows mean more messages. Replay the run to see how the conversation unfolded.

<p align="center">
  <a href="docs/assets/board.png"><img src="docs/assets/board.png" width="32%" alt="Board: assignments and replies"></a>
  <a href="docs/assets/members.png"><img src="docs/assets/members.png" width="32%" alt="Members: pause or stop a worker"></a>
  <a href="docs/assets/routing.png"><img src="docs/assets/routing.png" width="32%" alt="Settings: model routing and run limits"></a>
</p>

| Panel | What you can do |
| --- | --- |
| **Board** | Search the shared timeline. Post to one agent or `@all`. Everyone in the run can see these messages. |
| **Members** | Inspect worker status, pause or resume an agent, or stop it without deleting its workspace. |
| **Settings** | Choose the model and effort per task for the next run. Match tasks to approved models by text, image, audio or video input. Set a soft token limit and opt into up to three repair rounds. |

Swarm starts with two parallel workers by default and allows up to 16. Workers start from `@-` in Jujutsu or `HEAD` in Git, not from uncommitted edits. Add a `verifier` task to test a temporary integration snapshot. **Done** means the process finished; **Pass** means the verifier submitted a passing verdict. Swarm does not merge into your checkout or push for you. [Swarm guide](docs/swarm-web.md) · [Worker protocol](skills/swarm/SKILL.md) · [Example tasks](examples/tasks)

Use `after` in `worker.json` when a worker needs more than one branch. If a dependency fails or cannot be merged cleanly, the dependent task stays blocked.

## Working in Desktop

- **Time Machine** — Compare a recorded Jujutsu snapshot with `@` and recover it in a separate workspace without replacing your current files.
- **Artifacts Studio** — Filter changed files and session media by type. Preview audio and video, or open the containing folder in Windows.
- **Long conversations** — Desktop shows recent turns first. Select **Show earlier messages** to load the full history.
- **Updates** — Enable automatic release checks in **Settings → About**. Setup only downloads and launches after you approve. The app checks the installer against GitHub’s SHA-256 digest.

### Meet Inky

<p align="center"><img src="docs/assets/inky.png" width="790" alt="Inky waving, looking up, purring, being picked up, sleeping and cheering"></p>

Turn on **Show companion** in **Settings → About**. Drag Inky to another spot, right-click to stay or roam, and double-click to return to chat.

## Context, quota and notifications

<p align="center"><img src="docs/assets/usage.png" width="680" alt="Demo composer showing 58.5K of 200K context used and the quota remaining in two subscription windows"></p>

- **Context** shows tokens used by the last measured request, not your entire billing history.
- **Quota** shows what is *left*. For ChatGPT plans, it reads the account signed into Codex CLI. Hover for reset times. A dash means no limit was reported.
- **Notifications** show a generic Windows alert when a reply arrives in the background. With the app open, click to return to the conversation. Change this in **Settings → General → Notifications**.
- **Attachments** accept local audio and video up to 2 GiB per file. The agent receives a path, not raw binary in the prompt. Analysis depends on available tools and the model.

## Security

**FreeHand runs commands with your permissions.** Workspaces separate files, not access rights. Use a disposable VM for untrusted code. Do not paste secrets into task briefs or messages. Active model requests can exceed a soft token limit. [Upstream security model](https://github.com/microsoft/FreeHand/blob/main/docs/security.md)

## Development

[Build and test](docs/development.md) · [Windows host](desktop/README.md) · [Installer](desktop/setup/README.md) · [Report an issue](https://github.com/hazasaki/Freehand-Desktop/issues)

## License

[MIT](LICENSE). The adapter targets `freehand-ai==0.1.5`. Upstream excerpts, logos and derived artwork retain [Microsoft’s MIT notice](LICENSE.FreeHand). Trademarks belong to their owners. This project is independent and is not sponsored or endorsed by Microsoft.
