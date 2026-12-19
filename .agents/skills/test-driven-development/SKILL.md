---
name: test-driven-development
description: Use when implementing a feature or bug fix, before changing code. Also when designing a test strategy, adding tests for existing behavior, assessing whether assertions or mocks can catch regressions, or choosing between unit, integration, contract and end-to-end tests.
uses:
  - name: evolving-shared-contracts
    source: audacioustux/agents
  - name: verifying-before-completion
    source: audacioustux/agents
---

# Test-Driven Development (TDD)

## Overview

Write the test first. Watch it fail. Write minimal code to pass.

**Core principle:** If you didn't watch the test fail, you don't know if it tests the right thing.

**Violating the letter of the rules is violating the spirit of the rules.**

## When to use

- **New or changed behavior, including a bug fix:** use the full cycle below.
- **Test design, review or existing behavior:** start with `references/tests.md`. A characterization test can pass immediately. To demonstrate sensitivity, run that unchanged test against a known broken revision or introduce the specific fault in an isolated, disposable copy. Confirm it fails for the intended reason. That's a control, not reproduction of a reported bug. Never break the working checkout to manufacture RED. If you can't run the control, report the gap.
- **Refactoring only:** start at REFACTOR once the preserved behavior has green coverage. For new characterization tests, establish sensitivity as above.

**Exceptions (ask your human partner):**
- Throwaway prototypes
- Generated code
- Configuration files

Thinking "skip TDD just this once"? Stop. That's rationalization.

## The Iron Law

```
NO BEHAVIOR CHANGE WITHOUT A FAILING TEST FIRST
```

Wrote the behavior change before its test? Discard your premature implementation and start over. Preserve existing work; if the changes are intertwined, start from an isolated pre-change copy.

**No exceptions:**
- Don't keep it as "reference"
- Don't "adapt" it while writing tests
- Don't look at it
- Delete means delete

Implement fresh from tests. Period.

A test that only ran after the fix hasn't shown it would catch the bug. See `references/why-test-first.md`.

## Red-Green-Refactor

```mermaid
flowchart LR
    N1["RED<br/>Write failing test"] --> N2{"Verify fails<br/>correctly"}
    N2 -->|"yes"| N3["GREEN<br/>Minimal code"]
    N2 -->|"wrong<br/>failure"| N1
    N3 --> N4{"Verify passes<br/>All green"}
    N4 -->|"yes"| N5["REFACTOR<br/>Clean up"]
    N4 -->|"no"| N3
    N5 -->|"stay<br/>green"| N4
    N4 --> N6(("Next"))
    N6 --> N1
    style N1 fill:#ffcccc
    style N3 fill:#ccffcc
    style N5 fill:#ccccff
```

### RED - Write Failing Test

Name the regression, the public boundary (seam) where a caller would notice it, and what this check will miss. Confirm the seam before writing the test. For a choice of test level, doubles, persistence or concurrency, read `references/tests.md`.

Write one test for that behavior. Finish its cycle before writing the next, rather than committing to a whole suite against an imagined interface.

Example: the previous cycle already established the three-attempt limit and propagation of the last error. Its test rejects attempts one through three with distinct errors, expects the third error by identity and checks exactly three calls. Now the defect is that success after two failures loses its return value.

<Good>

```typescript
test('returns the third attempt’s result after two failures', async () => {
  let attempts = 0;
  const operation = async () => {
    attempts++;
    if (attempts < 3) throw new Error('fail');
    return 'success';
  };

  const result = await retryOperation(operation);

  expect(result).toBe('success');
  expect(attempts).toBe(3);
});
```
Clear name, tests real behavior, one thing

</Good>

<Bad>

```typescript
test('retry works', async () => {
  const mock = jest.fn()
    .mockRejectedValueOnce(new Error())
    .mockRejectedValueOnce(new Error())
    .mockResolvedValueOnce('success');
  await retryOperation(mock);
  expect(mock).toHaveBeenCalledTimes(3);
});
```
Counting attempts alone would miss a retry that drops the successful result.

</Bad>

**Requirements:**
- One behavior
- Clear name
- Real code (no mocks unless unavoidable)

### Verify RED - Watch It Fail

**MANDATORY. Never skip.** Use the repository's focused test command. Check that the intended case actually ran.

Confirm:
- Test fails (not errors)
- Failure message is expected
- Fails because feature missing (not typos)

**Test passes?** Stop. Check the input, boundary and expectation against the report. An easier case that already works is not a reproduction.

**Test errors?** Fix error, re-run until it fails correctly.

### GREEN - Minimal Code

Write simplest code to pass the test.

<Good>

```typescript
async function retryOperation<T>(fn: () => Promise<T>): Promise<T> {
  for (let i = 0; i < 3; i++) {
    try {
      return await fn();
    } catch (e) {
      if (i === 2) throw e;
    }
  }
  throw new Error('unreachable');
}
```
`return await fn()` preserves the result and keeps an asynchronous rejection inside the `try`. The success case alone cannot establish the retry limit or final error.

</Good>

<Bad>

```typescript
async function retryOperation<T>(
  fn: () => Promise<T>,
  options?: {
    maxRetries?: number;
    backoff?: 'linear' | 'exponential';
    onRetry?: (attempt: number) => void;
  }
): Promise<T> {
  // YAGNI
}
```
Over-engineered

</Bad>

Don't add features, refactor other code, or "improve" beyond the test.

### Verify GREEN - Watch It Pass

**MANDATORY.** Rerun the same case. If it still fails, fix the implementation, not the expectation. Check affected callers and required project gates within the authorized scope. Investigate failures, including ones outside the new test; don't hide them or silently expand the change.

For completion claims use `verifying-before-completion` if available; otherwise report exactly what ran, failed, was skipped or remains unverified. A focused pass isn't a suite pass.

### REFACTOR - Clean Up

After green only:
- Remove duplication
- Improve names
- Extract helpers

Keep tests green. Don't add behavior.

### Repeat

Next failing test for next feature.

## Good Tests

| Quality | Good | Bad |
|---------|------|-----|
| **Minimal** | One outcome, including its required side effects | `test('validates email and domain and whitespace')` |
| **Clear** | Name describes behavior | `test('test1')` |
| **Shows intent** | Demonstrates desired API | Obscures what code should do |

If the change alters a shared interface, use `evolving-shared-contracts` if installed; otherwise check compatibility between the writers and readers that can actually meet.

### Deeper references

The loop above is the law; these cover the judgement it does not encode.

| Read | When |
|------|------|
| `references/tests.md` | Choosing what a test should assert, and where it belongs |
| `references/interface-design.md` | The code under test is awkward to call — usually a design signal, not a testing one |
| `references/deep-modules.md` | Deciding what belongs behind an interface before you commit tests to its shape |
| `references/mocking.md` | Reaching for a mock; read before, not after |
| `references/refactoring.md` | The REFACTOR step, once green |

## Common Rationalizations

| Excuse | Reality |
|--------|---------|
| "Too simple to test" | Simple code breaks. Test takes 30 seconds. |
| "I'll test after" | An immediate pass after a change hasn't shown the test detects it. For existing behavior, use the characterization control above. |
| "Tests after achieve same goals" | Tests-after = "what does this do?" Tests-first = "what should this do?" |
| "Already manually tested" | Ad-hoc ≠ systematic. No record, can't re-run. |
| "Deleting X hours is wasteful" | Sunk cost fallacy. Keeping unverified code is technical debt. |
| "Keep as reference, write tests first" | You'll adapt it. That's testing after. Delete means delete. |
| "Need to explore first" | Fine. Throw away exploration, start with TDD. |
| "Test hard = design unclear" | Listen to test. Hard to test = hard to use. |
| "TDD will slow me down" | TDD faster than debugging. Pragmatic = test-first. |
| "Manual test faster" | Manual doesn't prove edge cases. You'll re-test every change. |
| "Existing code has no tests" | You're improving it. Add tests for existing code. |

## Red Flags - STOP and Start Over

These are observable states, not excuses. The excuses and their rebuttals live in
Common Rationalizations above.

- A behavior change implemented before its test
- A purported reproduction that passes against the unfixed code
- Can't explain why the test failed
- Tests deferred to "later"
- Reaching for an exception for this one case

**Stop the behavior change. Discard any premature implementation as above and return to RED.**

## Example: Bug Fix

**Bug:** Empty email accepted. The existing `submitForm` forwards every input to `sendForm`, which returns `{ error: undefined }` even for an empty email. Preserve that dispatch for valid input.

**RED**
```typescript
test('rejects empty email', async () => {
  const result = await submitForm({ email: '' });
  expect(result.error).toBe('Email required');
});
```

**Verify RED**
```bash
$ npm test -- form.test.ts -t 'rejects empty email'
FAIL: expected 'Email required', got undefined
```

**GREEN**
```typescript
function submitForm(data: { email: string }) {
  if (!data.email) {
    return { error: 'Email required' };
  }
  return sendForm(data);
}
```

**Verify GREEN**
```bash
$ npm test -- form.test.ts -t 'rejects empty email'
PASS
```

**REFACTOR**
Extract validation for multiple fields if needed.

## Verification Checklist

Before marking work complete:

- [ ] Each changed behavior has a test, not one test per helper
- [ ] Saw each intended failure before implementing that change
- [ ] Wrote the minimal fix and saw the same case pass
- [ ] The checks exercise the real behavior, including material failure paths
- [ ] Reported results and gaps at the scope actually verified

## When Stuck

| Problem | Solution |
|---------|----------|
| Don't know how to test | Write wished-for API. Write assertion first. Ask your human partner. |
| Test too complicated | Design too complicated. Simplify interface. |
| Must mock everything | Code too coupled. Use dependency injection. |
| Test setup huge | Extract helpers. Still complex? Simplify design. |

## Debugging Integration

Bug found? Write failing test reproducing it. Follow TDD cycle. Test proves fix and prevents regression.

Never fix bugs without a test.

## Testing Anti-Patterns

When adding mocks or test utilities, read `references/testing-anti-patterns.md` to avoid common pitfalls:
- Testing mock behavior instead of real behavior
- Adding test-only methods to production classes
- Mocking without understanding dependencies

## Final Rule

```
Changed behavior → test exists and failed first
Otherwise → not TDD
```

No exceptions without your human partner's permission.
