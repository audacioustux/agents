---
name: reviewing-ux-in-browser
description: Use when a runnable app, preview URL, local server, or built page is available and the UI needs browser-based verification. Covers screenshots, responsive checks, theme checks, keyboard walkthroughs, console/network review, dynamic content, and final QA notes. Tool-agnostic; use whatever browser automation or DevTools tools are available.
uses:
  - name: building-accessible-interfaces
    source: audacioustux/agents
  - name: verifying-terminal-interfaces
    source: audacioustux/agents
---

# Browser UX QA Review

## Role

Verify UI behavior in a real browser rather than relying only on static code review.

Use available tools such as browser automation, DevTools, Playwright, screenshots, accessibility snapshots, console logs, network inspection, and performance traces. If no tools are available, provide a manual QA script the user can run.

This skill covers browser surfaces. For an interactive CLI or TUI, the surface
is a terminal and the technique is different — see `verifying-terminal-interfaces`.

## When to use

Use for:

- final UI review before closing work,
- visual regression-style checks,
- forms, drawers, dialogs, menus, filters, search, checkout, onboarding, account, and dynamic result pages,
- reports of broken layout, inaccessible controls, slow interactions, console errors, or network failures,
- validating light/dark themes and responsive behavior.

## Review procedure

### 1. Establish the task path

Identify the main user goal, required screens, primary action, and expected completion state.

Do not explore randomly first. Start with the intended task and note deviations.

For a fresh review with a comparison, record current findings before reading
old reports or detector output. Then revisit this target's earlier issues under
matching conditions: fixed, partly fixed, still present or untested. A desktop
fix doesn't clear an unvisited mobile dark state.

### 2. Capture baseline states

Check:

- initial load,
- loading state,
- empty state,
- populated state,
- error or failed-network state where practical,
- success/completion state,
- authenticated/unauthenticated state where relevant.

**For a visual cleanup, capture what must survive before editing.** Reviewing
an existing patch? Use the original build or prior traces and tests. For each
changed control and distinct state, note the item, action and result: where a
link goes, which field and value a form sends, or what changes. Include
secondary actions and menus. Try apparent decoration too: a parent can handle
clicks on a badge, or the badge can supply a link's accessible name.
Use safe test data and isolated integrations for side effects. If that's not
possible, mark the action unverified rather than sending a real message or order.

### 3. Inspect visual and responsive behavior

At minimum, inspect:

- narrow mobile-sized viewport,
- tablet-ish width,
- desktop width,
- constrained container/panel width when relevant,
- light theme,
- dark theme,
- long labels or realistic content.

Look for wrapping, overflow, clipped controls, unstable shells, hidden primary actions, unreadable muted text, fallbacks that arrive too late, and visual frames that drew nothing: a blank or half-loaded ground where an image, video, canvas or effect belongs, at each width in turn, since a frame that draws at one width can be empty at another.

### 4. Walk the interaction path

Use mouse and keyboard:

- Tab through controls,
- activate with Enter/Space where appropriate,
- open and close overlays,
- type into inputs,
- submit invalid and valid forms,
- filter/search while observing layout stability,
- test Escape/back/cancel behavior,
- confirm focus restoration.

For touch gestures, try the intended movement, a page scroll starting on the
control and an interruption followed by another attempt without reloading.
Use `building-accessible-interfaces` if installed for interruption cases;
otherwise cancel mid-drag and check for a stray action or stuck control.
Report the engine and input: a narrow viewport or mouse drag doesn't test
touch, and a synthesized swipe doesn't verify a physical device.

Address controls by role and accessible name or stable test id, never by
position or generated class. After a reorder or redraw, find the item again
by a distinguishing detail such as its order number, then locate the action
inside it. Every row can legitimately say “Archive”. Stop on ambiguity.

After a visual cleanup, replay the actions from step 2 under matching conditions.
For repeated controls, try two different items: both “Preview” buttons can be
present yet open the first row's record. Compare results and accessible names,
not counts or handler names. Source changes suggest what to test, not what broke.
Distinguish regressions from agreed changes and pre-existing defects. Without
before evidence, report current behavior and leave preservation unverified.

For a change meant to persist, verify a final response confirming the change
for that item or read it back from the authoritative source. A toast, vanished
row, optimistic cache or `202 Accepted` isn't proof. If you can't confirm the
outcome, report it as unverified rather than repeating the action.

### 5. Check diagnostics

When tools allow, check:

- console errors and warnings,
- failed or suspicious network requests,
- slow requests on the critical path,
- excessive layout shifts,
- long tasks during interaction,
- accessibility tree names for icon-only controls,
- screenshot evidence for before/after.

### 6. Report with evidence

For each finding, include:

- where it occurs,
- exact reproduction steps,
- visible/user impact,
- suspected cause,
- suggested fix,
- verification step.

Use screenshots or concise textual observations when possible.

Close with what the review could not check, and with every assumption or stand-in the work ships (a placeholder image, a value the brief never gave), so nobody reads the pass as covering them.

## Acceptance gate

Do not mark UI work complete until:

- no blocking console/runtime errors appear on the reviewed path,
- primary path works with keyboard,
- primary actions remain reachable at constrained widths,
- visual cleanup preserves affected actions and their results except for agreed changes,
- overlays remain stable under dynamic content,
- light and dark themes both look intentional,
- normal and muted text remain readable,
- icon-only controls have accessible names,
- loading, empty, and error states are intentional.

## Manual QA script template

When browser tools are unavailable, provide this to the user:

1. Open the page in light theme and complete the primary task.
2. Repeat in dark theme.
3. Resize to a narrow mobile width and repeat the primary task.
4. Tab through the page and activate controls without a mouse.
5. Submit invalid form data and check the first error focus/message.
6. Type/filter quickly in dynamic panels and watch whether the shell jumps.
7. Open DevTools and check console errors plus failed network requests.
8. For custom touch gestures, try scrolling, interrupt a drag and try again without reloading.
9. Confirm loading, empty, error and success states, including whether saved changes persist on the intended item.
10. For a visual cleanup, compare the affected actions with the original, including links and fields outside the main path.

## Anti-patterns

- Declaring UI complete from code review alone when a runnable app or preview exists.
- Taking one desktop screenshot and skipping keyboard, responsive, theme, console, and network checks.
- Exploring randomly instead of following the user task path and expected completion state.
- Reporting subjective visual opinions without tying them to observable user impact.
