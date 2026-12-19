# agents

A curated corpus of agent skills plus the declarative configs for the router
and the deployed stacks.

Start at [`.agents/skills/README.md`](.agents/skills/README.md).

[`delivery/`](delivery/README.md) coordinates native OMP writers in an opt-in
session. It does not sandbox processes or replace Relay's unattended service.

[`relay/`](relay/README.md) queues coding-agent tasks for any repository and runs them as sandboxed,
headless Claude Code sessions on whichever account has quota to spare. It replaces `lanes`.
