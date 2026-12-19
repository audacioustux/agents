---
name: finishing-a-development-branch
description: Use when completed work needs a merge, PR or keep decision, or before discarding a development branch or cleaning up its worktree.
uses:
  - name: verifying-before-completion
    source: audacioustux/agents
---

# Finishing a Development Branch

Announce at start: "I'm using the finishing-a-development-branch skill to complete this work."

## The Process

### Step 1: Identify the Work

Before changing directories, record the feature checkout's absolute `WORKTREE_PATH`, local branch `topic` (empty if detached), full commit `TIP` and who created the workspace. If already elsewhere, target the original checkout with `git -C`.

```bash
git rev-parse --path-format=absolute --git-dir --git-common-dir --show-toplevel
git branch --show-current
git rev-parse --verify 'HEAD^{commit}'
git worktree list --porcelain
```

Different Git and common directories indicate a linked worktree, not ownership. Inventory local work now and again immediately before cleanup:

```bash
git -C "${WORKTREE_PATH:?}" --no-optional-locks status --porcelain -uall --ignored --ignore-submodules=none
```

**Any entry, error or incomplete scan blocks removal.** Even ordinary `git worktree remove` can delete ignored files. Keep the files, worktree and branch; show the paths (not contents) and ask what to do with those files. Neither “clean up” nor confirmed branch discard authorizes moving, committing or deleting them. No answer means leave them in place. If the user explicitly authorizes deletion of named paths, remove only those paths, then repeat the inventory. Don't bypass the check with stash, restore, clean, forced removal or a backup of your choosing.

You can still integrate the approved **committed** work separately. If intended changes exist only locally, stop: merging or pushing `TIP` would omit them.

### Step 2: Verify the Candidate

Before offering integration, use `verifying-before-completion` if available. Otherwise inspect actual results for the exact candidate and inputs; run only missing required checks and the smallest tests covering changed behavior and callers. Don't repeat covered checks. On failure or missing proof, report the gap and stop integration. Cleanup alone doesn't require a new test run.

### Step 3: Determine Base Branch

Use the agreed target from the task or PR. A common ancestor with `main` doesn't establish intent. Ask if uncertain; never guess a merge or PR destination.

### Step 4: Present Options

Unless the user already chose, present these choices and wait:

1. Merge locally into `<base>`
2. Push and open a PR against `<base>`
3. Keep the branch and workspace as-is

For detached HEAD, offer only a PR from a new branch or keeping the workspace. Never offer discard as routine cleanup.

### Step 5: Execute Choice

#### Merge Locally

Use a clean, exclusive, authorized checkout of the confirmed base. Check its actual branch and tip against the intended target. If another person or process uses it, leave it alone, even if clean. Arrange a separate authorized checkout or stop; don't switch, pull, stash or reset in a shared checkout or force a branch into a second worktree.

Merge the verified commit, not a moving branch. Don't implicitly update the base first.

```bash
git -C "${BASE_ROOT:?}" merge --no-autostash --no-overwrite-ignore "${TIP:?}"
```

If the merge stops on a conflict, resolve generated files by regenerating rather
than editing: lockfiles, schema dumps, compiled assets, snapshot fixtures. A
hand-merged lockfile describes a dependency graph neither branch ever resolved
or tested, and it passes review because nobody reads one. Take either side
wholesale, re-run the generator, and commit its output.

Apply Step 2 to the **merged result**. A fast-forward with identical inputs can already be covered; separate branch results don't prove a new merge. On conflict, failed merge or failed verification, report the state and preserve the branch and workspace. Only a verified merge can proceed to authorized cleanup.

#### Push and Open a PR

Confirm the remote, topic name and recorded full `TIP`. Guard the source: an empty push source **deletes** the remote ref.

```bash
git push -- "${remote:?}" "${TIP:?}:refs/heads/${topic:?}"
```

Stop on rejection; don't force. Use the project's forge and template, specifying the confirmed base and pushed branch. Include the change summary and actual verification evidence. Report the PR URL and **keep the workspace** for feedback.

#### Keep As-Is

Report the branch or detached tip and workspace path. Change nothing.

#### Explicit Discard Request Only

List the exact branch, unique commits and worktree path at risk. Wait for the user to type `discard`. This does not waive the file decision in Step 1 or any cleanup guard.

### Step 6: Cleanup Workspace

Only after an authorized, verified local merge or explicitly confirmed discard:

1. Require exclusive control of the target branch and workspace. Never remove the main checkout, a detached or host-managed workspace, or a linked worktree without evidence you created it manually for this task. A directory convention isn't evidence. Don't prune other registrations.
2. From **outside** the target in the same repository, recheck the recorded path, branch and `TIP` against `git worktree list --porcelain`. For a merge, confirm `git -C "${BASE_ROOT:?}" merge-base --is-ancestor "${TIP:?}" HEAD` succeeds on the verified base. Stop on any change, lock or uncertainty.
3. Repeat the Step 1 inventory **at the recorded path**. Only after a successful empty scan remove the owned linked worktree with `git worktree remove -- "${WORKTREE_PATH:?}"`. If refused, stop; keep the branch and report the blocker.
4. Delete only an authorized, no-longer-checked-out topic still at `TIP`: `git -C "${BASE_ROOT:?}" branch -d -- "${topic:?}"` after merge. If the configured upstream blocks deletion, retain the branch and report why. Reserve `-D` for the separately confirmed discard, never to override a failed `-d`. In a normal checkout there's no worktree removal; if the topic is still in use, leave it intact.

See `references/common-mistakes.md` for cleanup traps.

## History rewrites preserve content

Reordering, squashing, splitting, or rewording commits changes how the work is
told, never what it is. When the base stays put, the tree hash is invariant:
capture `git rev-parse <branch>^{tree}` before and compare after, and a
difference means a hunk was dropped or duplicated during the rewrite. No test
catches that, because the tests run on whatever survived.

That invariant holds only while the base is unchanged. Rebasing onto a moved
base changes the tree legitimately — the branch now carries upstream's work as
well — so the hashes differ and prove nothing. Do not reach for a diff
comparison instead: literal `git diff` output differs across bases whenever
upstream touched the same file at all (the `index` lines move), and
`git patch-id` survives a distant edit but differs once upstream changes a line
inside the few lines of context around your hunk. Both report a clean carry as
a failure.

For a moved base, read
`git range-diff --creation-factor=99 <old-base>..<old-tip> <new-base>..<new-tip>`.
It pairs commits by similarity and marks each `=` unchanged, `!` changed, `<`
present only before, or `>` present only after. Raise the creation factor: at
the default a commit whose context upstream shifted can score as unpaired and
print `<` even though it carried perfectly, sending you after a commit that
never went missing.

Every marker other than `=` is a prompt to look, never a verdict. A conflict
resolved correctly shows as changed for the same reason a botched one does, and
nothing mechanical separates them. Open the marked commit and read it.

Anchor any of these on your own pre-rewrite tip, not the remote's. With unpushed
commits those differ for ordinary reasons, and a check that fires on every
branch is one you stop reading.
