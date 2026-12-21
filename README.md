# agents

A curated corpus of agent skills plus the declarative configs for the router
and the deployed stacks.

Start at [`.agents/skills/README.md`](.agents/skills/README.md). For documentation changes, see [writing technical documentation](.agents/skills/writing-technical-documentation/SKILL.md).

[How OMP runs a change](docs/delivery/README.md) covers model routing, supervised batches and recovery after interruption.

[`relay/`](relay/README.md) queues coding-agent tasks for any repository and runs them as sandboxed,
headless Claude Code sessions on whichever account has quota to spare. It replaces `lanes`.
