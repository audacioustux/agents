# The Four Phases

Full walkthrough of each debugging phase with worked examples.

You MUST complete each phase before proceeding to the next.

### Phase 1: Root Cause Investigation

**BEFORE attempting ANY fix:**

1. **Read Error Messages Carefully**
   - Don't skip past errors or warnings
   - They often contain the exact solution
   - Read stack traces completely
   - Note line numbers, file paths, error codes

2. **Reproduce Consistently**
   - Can you trigger it reliably?
   - What are the exact steps?
   - Use evidence from the real entry point (UI, API, CLI). Don't replay a
     demonstrated failure just to meet a count, or repeat a live side effect.
     To establish **repeatability**, look for two independent occurrences from
     reset starting states. Two observations of one stuck value don't count.
     If needed, reproduce safely in isolation, not through a test-only hook.
   - Confirm state by inspecting it; never inject or force the symptom. A bug you
     put there by writing the bad value yourself tells you nothing about how the
     value actually arrives, and the fix will target a path production never takes
   - If not reproducible → gather more data, don't guess

3. **Check Recent Changes**
   - What changed that could cause this?
   - Git diff, recent commits
   - New dependencies, config changes
   - Environmental differences

4. **Gather Evidence in Multi-Component Systems**

   **WHEN system has multiple components (CI → build → signing, API → service → database):**

   **BEFORE proposing fixes, add diagnostic instrumentation:**
   ```
   For EACH component boundary:
     - Compare safe diagnostic values on entry and exit. For secrets, user content or uncertain sensitivity, use only non-sensitive presence, shape or counts.
     - Verify environment/config propagation
     - Check state at each layer

   Run once to gather evidence showing WHERE it breaks
   THEN analyze evidence to identify failing component
   THEN investigate that specific component
   ```

   **WHEN the failure is one you cannot observe** (audio, video, animation,
   timing, a device you do not hold, anything a user reports and you cannot
   watch): the log is your only sense organ and the user is the judge. Build the
   record before theorising, and make it answer the question — ordered events
   with timestamps and a correlation id, counts rather than payloads for
   high-volume data, and never secrets or raw user content.

   Instrumentation must swallow its own errors. A logger that throws into the
   path it observes converts a bug you were measuring into a different bug you
   caused, and the log stops at exactly the moment of interest.

   Show the instrumentation plan and get agreement before writing it. It touches
   files the bug never touched, so an unreviewed pass makes the diff harder to
   read than the defect it chases.

   **Example: did the signing identity reach the next process?** Put this
   probe inside each real step (workflow, build, signing). Label the steps
   separately. Never dump the environment, list identities or sign an artifact
   to check propagation. Keep tracing off wherever secrets are used.

   ```sh
   (
     set +x
     if [ -z "${IDENTITY+set}" ]; then
       echo 'IDENTITY: unset'
     elif [ -z "${IDENTITY:+nonempty}" ]; then
       echo 'IDENTITY: empty'
     else
       echo 'IDENTITY: nonempty'
     fi
   ) || :
   ```

   `nonempty` in the workflow and `unset` at build entry narrows the loss to
   that handoff. These markers don't prove equality or validity. No output
   means no observation, not an unset variable.

5. **Trace Data Flow**

   **WHEN error is deep in call stack:**

   See `references/root-cause-tracing.md` in this directory for the complete backward tracing technique.

   **Quick version:**
   - Where does bad value originate?
   - What called this with bad value?
   - Keep tracing up until you find the source
   - Fix at source, not at symptom

### Phase 2: Pattern Analysis

**Find the pattern before fixing:**

1. **Find Working Examples**
   - Locate similar working code in same codebase
   - What works that's similar to what's broken?

2. **Compare Against References**
   - If implementing pattern, read reference implementation COMPLETELY
   - Don't skim - read every line
   - Understand the pattern fully before applying

3. **Identify Differences**
   - What's different between working and broken?
   - List every difference, however small
   - Don't assume "that can't matter"

4. **Understand Dependencies**
   - What other components does this need?
   - What settings, config, environment?
   - What assumptions does it make?

### Phase 3: Hypothesis and Testing

**Scientific method:**

1. **Form Single Hypothesis**
   - State clearly: "I think X is the root cause because Y"
   - Write it down
   - Be specific, not vague

2. **Test Minimally**
   - Make the SMALLEST possible change to test hypothesis
   - One variable at a time
   - Don't fix multiple things at once

3. **Verify Before Continuing**
   - Did it work? Yes → Phase 4
   - Didn't work? Form NEW hypothesis
   - DON'T add more fixes on top

4. **When You Don't Know**
   - Say "I don't understand X"
   - Don't pretend to know
   - Ask for help
   - Research more

### Phase 4: Implementation

**Fix the root cause, not the symptom:**

1. **Create Failing Test Case**
   - Simplest possible reproduction
   - Automated test if possible
   - One-off test script if no framework
   - MUST have before fixing
   - Use `test-driven-development` if available; otherwise check that the test fails for the original reason before fixing

2. **Implement Single Fix**
   - Address the root cause identified
   - ONE change at a time
   - No "while I'm here" improvements
   - No bundled refactoring

3. **Verify Fix**
   - Test passes now?
   - Does the original user path work, including affected callers?
   - Use `verifying-before-completion` if available; otherwise inspect results for the exact fix and inputs and run only missing checks.

4. **If Fix Doesn't Work**
   - STOP
   - Count: How many fixes have you tried?
   - If < 3: Return to Phase 1, re-analyze with new information
   - **If ≥ 3: STOP and question the architecture (step 5 below)**
   - DON'T attempt Fix #4 without architectural discussion

5. **If 3+ Fixes Failed: Question Architecture**

   **Pattern indicating architectural problem:**
   - Each fix reveals new shared state/coupling/problem in different place
   - Fixes require "massive refactoring" to implement
   - Each fix creates new symptoms elsewhere

   **STOP and question fundamentals:**
   - Is this pattern fundamentally sound?
   - Are we "sticking with it through sheer inertia"?
   - Should we refactor architecture vs. continue fixing symptoms?

   **Discuss with your human partner before attempting more fixes**

   This is NOT a failed hypothesis - this is a wrong architecture.
