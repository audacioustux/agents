# agents

A curated corpus of agent skills plus the declarative configs for the router
and the deployed stacks.

Start at [`.agents/skills/README.md`](.agents/skills/README.md).

[Delivery experiments and recovery limits](docs/delivery/README.md) compare supervised OMP batches with Relay and define what to test before unattended use.

[`relay/`](relay/README.md) queues coding-agent tasks for any repository and runs them as sandboxed,
headless Claude Code sessions on whichever account has quota to spare. It replaces `lanes`.
