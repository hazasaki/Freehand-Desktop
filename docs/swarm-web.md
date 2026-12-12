# Using Swarm in Freehand Desktop

Open a trusted repository with at least one commit, then start a new conversation. Ask for two workers and tell them which files they can change. Add a `verifier` when you want to check the combined revision. For example:

> Use Swarm. Have `api` document the public entry points, `tests` review test coverage and `verifier` check their reports against the code. Do not change application code or push anything.

Open **Swarm** in the chat header, or select the tab next to **Files** and **Git**. Choose a run from this conversation. A new run gets its own board; workers are identified by their handle within that run.

## Follow the work

- **Board** lists assignments and messages. Search by text or `@handle`. A direct message is visible to the whole run. Queued means delivered to the inbox, not read. Sending a message does not restart a finished worker.
- **Members** shows each task’s status and reported usage. A pending task is waiting for a dependency or a slot. A paused worker still occupies a slot. Pausing the worker may not freeze an external command it started. Stop leaves the workspace available for review.
- **Graph** shows message direction and volume. Replay follows the order of posts in the board. The panel keeps the most recent 512 events for the feed and replay.
- **Settings** applies to the next run. In **Task routing**, use the full task path, such as `api/tests`, then choose a model and effort supported by your provider. Clear both fields and save to remove that preset. A plan can also put a `worker.json` file next to `task.md`, for example `{"model":"your-model-id","effort":"high"}`. A session preset takes precedence over the corresponding file setting.

## Review before merging

Swarm starts workers from `@-` in a Jujutsu workspace and `HEAD` in Git. In a colocated repository it uses Jujutsu. Commit any work you want inherited first. Use `jj diff --from <base> --to <result>` or `git diff <base> <result>` to inspect a worker's changes.

A top-level `verifier` waits for the other tasks. Failed workers or unresolved merge conflicts block verification. A passing verdict records the evidence supplied by the verifier; inspect it before accepting the changes. No verifier means verification was not requested. Swarm does not update the main checkout or push branches on your behalf.

## Troubleshooting

- **Missing panel:** check the [adapter and server version](development.md#web-swarm-skill-and-desktop). Wait for active work and terminals to finish before relaunching Desktop.
- **Interrupted / stale:** the coordinator has not sent a heartbeat for more than 20 seconds. This does not establish that all workers have exited. Check workspaces before retrying.
- **Legacy preview:** the HTML snapshot linked by `swarm-ui:` is read-only. Open the Swarm tab for worker controls, routing and replay.

For CLI commands, limits and recovery, see the [worker protocol](../skills/swarm/SKILL.md) and [development guide](development.md).
