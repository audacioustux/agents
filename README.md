# agents

A curated corpus of agent skills plus the declarative configs for the router
and the deployed stacks.

Start at [`.agents/skills/README.md`](.agents/skills/README.md).

[`delivery/`](delivery/README.md) coordinates isolated OMP writers, scouts and
reviewers in bounded sessions. It does not sandbox processes or rotate accounts.

[`relay/`](relay/README.md) queues coding-agent tasks for any repository and runs them as sandboxed,
headless Claude Code sessions on whichever account has quota to spare. It replaces `lanes`.
