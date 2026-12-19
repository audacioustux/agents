---
name: cleaning-ai-slop
description: Use when cleaning up generated source code, including requests to deslop code or remove AI patterns from an implementation while preserving behavior. Not for prose, visual design, or a review that only reports findings.
uses:
  - name: reviewing-for-bloat
    source: audacioustux/agents
  - name: critiquing-visual-design
    source: audacioustux/agents
  - name: editing-prose
    source: audacioustux/agents
---

# AI Slop Cleaner

A corrective discipline for cleaning AI-generated code, run after generation.

The core problem: LLMs produce code that works but carries distinctive smells — over-commenting, unnecessary abstractions, defensive paranoia for impossible scenarios, verbose naming. Left unchecked, these accumulate into a codebase harder to read and maintain than hand-written code.

This skill removes those smells systematically, one category at a time, without changing behavior. It is the corrective counterpart to `reviewing-for-bloat`: that skill finds and reports; this one fixes, under gates that make the fixes safe.

## Hard Gates

These rules have no exceptions.

1. **Lock behavior before cleaning.** Run existing tests. If coverage is insufficient, add regression tests for the code you're about to touch. No test coverage, no cleanup.
2. **One smell category per pass.** Do not mix dead-code removal with naming fixes. Complete one pass, verify, then start the next.
3. **Run tests after every pass.** If tests fail, revert the pass and investigate. Do not proceed to the next category.
4. **Stay in scope.** Only touch files that were generated or modified by AI. Do not expand into "nearby" code that looks like it could use improvement.
5. **Preserve behavior exactly.** If a cleanup changes observable behavior — even if you think the new behavior is "better" — revert it. Behavior changes require a separate task.

## When to use

- After a code-generation session when the implementation works but reads like AI wrote it
- When asked to clean up generated code in a PR, not just review it
- When the user explicitly asks to clean up or deslop code

## When NOT to use

- For review only, use `reviewing-for-bloat` if available; otherwise report concrete findings without editing.
- For an existing letter, memo or article, use `editing-prose` if available; otherwise preserve the writer's meaning and voice. “Deslop” alone doesn't mean code.
- Code that was written by humans (different smells, different treatment)
- A design that looks AI-generated: use `critiquing-visual-design` if installed; either way, nothing here applies to how a screen looks
- When tests don't exist and can't be added quickly (lock behavior first)
- Mid-implementation — finish the feature, then clean

## Smell Categories

Passes execute in this order. Each pass completes fully before the next begins.

### Pass 1: Dead Code

Remove code that serves no purpose.

- Unused imports
- Unused variables and parameters
- Unreachable branches
- Commented-out code blocks
- Empty error handlers that swallow exceptions

Detection: compiler warnings, linter output, IDE grayed-out symbols. Trust the tooling.

### Pass 2: Over-Commenting

Remove comments that restate what the code already says.

Targets:

- `// Initialize the counter` above `let counter = 0`
- `// Return the result` above `return result`
- JSDoc that repeats the function signature with no additional insight
- Section dividers that add no information (`// --- Helper Functions ---`)
- File headers that describe what is obvious from the filename

Keep: comments that explain *why*, not *what*. Comments about non-obvious constraints. Links to external documentation or issues.

Where a constraint comment can become executable, encode it first, then delete it: a type that makes the bad state unrepresentable, a named constant, an assertion, a test. A comment saying the buffer must stay under 4 KB is advice a reader can miss; a check that fails at 4 KB is not. Only delete once the constraint is enforced somewhere — otherwise the comment was the only thing holding it.

### Pass 3: Unnecessary Abstractions

Remove indirection that serves no purpose.

Targets:

- Helper functions called exactly once (inline them)
- Wrapper classes that delegate everything to one inner object
- Configuration objects for things that will never be configured
- Factory functions that always produce the same thing
- Interface/type definitions used by a single implementation with no plans for more

Test: if removing the abstraction makes the code shorter *and* equally readable, it was unnecessary.

### Pass 4: Defensive Paranoia

Remove error handling for scenarios that cannot occur.

Targets:

- Null checks on values that are guaranteed non-null by the type system
- Try-catch blocks around code that cannot throw
- Speculative validation of internal function parameters, where no observed failure produced the check
- Fallback values for required fields
- Redundant type assertions

Keep: validation at system boundaries (user input, external APIs, file I/O). Error handling where the runtime genuinely can fail. Also keep an internal check that a demonstrated failure put there — `systematic-debugging` prescribes layered validation once a value has been observed arriving invalid, and such a check is evidence rather than paranoia.

Decide it by behaviour, not by history. Delete the check and run the suite. A test that now fails is describing the invalid-value path the check exists to close, so restore it. A green suite is not yet permission to delete: it says no test covers that path, which is equally consistent with a speculative check and with a real guard whose coverage was never written. Resolve it by trying to reach the check — construct the input that would trip it. If you can, the path is real: restore the check and leave the test behind. If the type system or the call graph makes it unreachable, the check was paranoia and the deletion stands. Commit co-location settles nothing here, since a model writing new code commits speculative checks and their tests together.

Unreachability is only as strong as what the compiler actually controls. Trace the value back: if it entered through a cast, a deserializer, an FFI or RPC boundary, or any `any`-typed hop, its type is an assertion someone wrote, not a proof, and the check is a boundary guard that this pass keeps.

### Pass 5: Verbose Naming

Shorten names that carry redundant information.

Targets:

- `getUserDataFromDatabase` → `getUser` (where else would it come from?)
- `userAccountStatus` → `status` (when used inside a `User` class, the prefix is redundant)
- `handleButtonClickEvent` → `onClick`
- `responseDataObject` → `response`
- `tempVariableForCalculation` → `temp` or inline it

Rule: a name should be as short as possible while remaining unambiguous in its scope. Longer scope = longer name. Short scope = short name.

### Pass 6: LLM Filler

Remove artifacts of LLM generation style.

Targets:

- Emoji in code, comments, or commit messages (unless the project uses them intentionally)
- Conversational tone in comments ("Let's", "Now we need to", "Great!")
- Excessive `console.log` / `print` statements added "for debugging"
- Redundant type annotations where inference handles it
- Overly structured code that follows a template pattern rather than the natural shape of the problem

## Process

```text
1. Identify scope (which files to clean)
2. Run existing tests — all must pass before starting
3. Add regression tests if coverage is thin
4. Execute the next applicable pass in order and run the tests covering it
5. Repeat for the remaining categories
6. Run the project's required final checks
```

Skip passes with no findings. Keep the changes separable by category, for example by recording each pass's diff. Only commit when authorized, following the project's grouping rules.

## Anti-patterns

Rewriting working code, dropping error handling, mass-reformatting. See `references/anti-patterns.md`.

## Red Flags

Stop and reconsider if you catch yourself thinking:

- "This is taking too long, let me batch the remaining passes"
- "I'll just quickly fix this other file too"
- "The tests are probably fine, I don't need to run them again"
- "This behavior should be different anyway"
- "I don't need tests for this — it's just removing comments"

## Completion Standard

Cleanup is done when:

- All applicable passes have been executed in order
- Tests passed after every individual pass
- Required final checks passed on the combined change
- No behavior has changed
- Changes are scoped to the identified files only

If any of these are not met, the cleanup is not complete.

## Minimal Checklist

During cleanup, verify against this list:

- [ ] Behavior is locked with tests before starting
- [ ] Current pass targets one smell category only
- [ ] Tests passed after the current pass
- [ ] No files outside the defined scope were touched
- [ ] No behavior was changed
