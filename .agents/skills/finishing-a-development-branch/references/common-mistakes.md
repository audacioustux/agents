# Common Mistakes

Failure modes seen when finishing a branch, and what to do instead.

| Symptom | Action |
|---|---|
| Each branch passed separately | Check the actual merge result under Step 2. |
| Only ignored files remain | Ordinary removal can still erase them. Follow Step 1. |
| The current directory changed during integration | Target the path recorded before the merge, not the current checkout. |
| A worktree is under `.worktrees/` or the legacy global directory | Neither proves who created it. Apply Step 6. |
| The PR opened successfully | Leave the workspace available for feedback. |
| Branch deletion or worktree removal refused | Stop; a refusal isn't permission to force it. |
