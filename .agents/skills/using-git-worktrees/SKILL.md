---
name: using-git-worktrees
description: Use before starting work that needs isolation from the current checkout, or when a new worktree may have started on the wrong commit. Not for plan execution or cleanup.
uses:
  - name: verifying-before-completion
    source: audacioustux/agents
---

# Using Git Worktrees

## Overview

Ensure work happens in an isolated workspace. Prefer your platform's native worktree tools. Fall back to manual git worktrees only when no native tool is available.

**Core principle:** Detect existing isolation first. Then use native tools. Then fall back to git. Never fight the harness.

**Announce at start:** "I'm using the using-git-worktrees skill to set up an isolated workspace."

## Step 0: Detect Existing Isolation

In the source checkout, record the Git directory, common directory, root, branch and **full starting commit** before creating anything. Set `base_ref` to the requested start if specified; otherwise use the current local tip, including unpushed commits.

```bash
git rev-parse --path-format=absolute --git-dir --git-common-dir --show-toplevel
git rev-parse --show-superproject-working-tree
git branch --show-current
START_HEAD=$(git rev-parse --verify --end-of-options "${base_ref:-HEAD}^{commit}") && printf '%s\n' "$START_HEAD"
```

Carry the last output as `START_HEAD` across tool calls, not a moving branch name. If resolution fails (including an unborn branch), stop and clarify the start. Uncommitted files don't travel with a commit; establish how to access any required ones without changing the source.

Different Git and common directories indicate a linked worktree. A superproject path identifies a submodule: confirm which repository the task targets, not just where its `.git` file lives.

**Already in the assigned linked worktree?** Don't nest another. Confirm any requested start, report its path and branch (or detached HEAD), then go to Step 3. A linked checkout can still be shared: secure exclusive use before setup or branch changes; don't repurpose someone else's workspace.

Has the user already indicated their worktree preference in your instructions? If not, ask for consent before creating a worktree:

> "Would you like me to set up an isolated worktree? It protects your current branch from changes."

Honor any existing declared preference without asking. If the user declines consent, work in place and skip to Step 3.

## Step 1: Create Isolated Workspace

**You have two mechanisms. Try them in this order.**

### 1a. Native Worktree Tools (preferred)

Use the native mechanism if available (for example `EnterWorktree`, `/worktree` or `--worktree`). Pass the saved commit if supported. Set `path` to the returned workspace root, even if the tool didn't change directories. Continue to Step 2.

Native tools handle directory placement, branch creation, and cleanup automatically. Using `git worktree add` when you have a native tool creates phantom state your harness can't see or manage.

Only proceed to Step 1b if you have no native worktree tool available.

### 1b. Git Worktree Fallback

**Only use this if Step 1a does not apply** — you have no native worktree tool available. Create a worktree manually using git.

#### Directory Selection

Choose `LOCATION` from the source root in this order. Explicit user preference always beats observed filesystem state.

1. **Check your instructions for a declared worktree directory preference.** If the user has already specified one, use it without asking.

2. **Check for an existing project-local worktree directory:**
   ```bash
   ls -d .worktrees 2>/dev/null     # Preferred (hidden)
   ls -d worktrees 2>/dev/null      # Alternative
   ```
   If found, use it. If both exist, `.worktrees` wins.

3. **Check for an existing global directory:**
   ```bash
   project=$(basename "$(git rev-parse --show-toplevel)")
   ls -d "$HOME/.local/share/agent-worktrees/$project" 2>/dev/null
   ```
   If found, use it (backward compatibility with legacy global path).

4. **If there is no other guidance available**, default to `.worktrees/` at the project root.

#### Safety Verification (project-local directories only)

For an in-repo location, check **only the selected directory** from the source root:

```bash
git check-ignore -q -- "${LOCATION:?}/"
```

Proceed only on exit 0. On 1 (not ignored), use an approved external location or ask; never edit or commit ignore rules as a setup side effect. Other errors stop setup. Skip this check outside the repository.

#### Create the Worktree

```bash
path="${LOCATION:?}/${BRANCH_NAME:?}" &&
  git worktree add -b "$BRANCH_NAME" -- "$path" "${START_HEAD:?}"
```

If creation fails, including sandbox denial, report the blocker. Don't fall back to editing the original checkout without explicit permission.

## Step 2: Verify the New Worktree

Native tools can return success at the remote default branch. Before installing, testing or editing, inspect the **destination**, not the shell you started in:

```bash
git -C "${path:?}" rev-parse --show-toplevel
git -C "${path:?}" branch --show-current
git -C "${path:?}" rev-parse --verify 'HEAD^{commit}'
```

Require the intended distinct root, expected branch or detached state, and exact `START_HEAD`.

If the tip is behind, advance it **only** on a new, exclusive, clean branch (including no ignored or untracked files), with permission:

```bash
git -C "${path:?}" merge-base --is-ancestor HEAD "${START_HEAD:?}" &&
  git -C "$path" merge --ff-only --no-overwrite-ignore "$START_HEAD"
```

Recheck the destination. On errors or any other mismatch (even extra commits), stop and report both tips; never reset to make them match.

Record which workspace you created and how. Use its verified absolute path for all subsequent work.

## Step 3: Project Setup

Follow the project's setup instructions in the selected workspace. Install only missing prerequisites; a manifest alone doesn't tell you which package manager to use.

## Step 4: Verify Clean Baseline

Use `verifying-before-completion` if available; otherwise inspect matching results for this exact start and inputs, and run only missing required or relevant baseline checks.

**If tests fail:** Report failures, ask whether to proceed or investigate.

**If tests pass:** Report ready.

### Report

```
Worktree ready at <full-path>
Start: <commit>; baseline: <checks and observed results>
Ready to implement <feature-name>
```

## Common Mistakes

Nested worktrees, wrong base, forgetting cleanup. See `references/common-mistakes.md`.

## Red Flags

- `#1`: use a native worktree tool (`EnterWorktree`, `/worktree`, `--worktree`) when one exists — `git worktree add` is fallback only.
- Skip Step 0's isolation detection, skip the directory-priority list, or skip the ignore check before `git worktree add`.
- Proceed with failing baseline tests instead of reporting.
