---
name: building-accessible-interfaces
description: Use when implementing or reviewing accessibility, keyboard behavior, focus management, forms, validation, Back in multi-step flows, icon-only controls, reduced motion, target sizes, interrupted drags or swipes, announcements, and assistive-technology semantics. Stack-agnostic.
uses:
  - name: animating-interface-motion
    source: audacioustux/agents
  - name: building-color-systems
    source: audacioustux/agents
  - name: refining-typography
    source: audacioustux/agents
  - name: writing-interface-copy
    source: audacioustux/agents
  - name: building-responsive-layouts
    source: audacioustux/agents
---

# Accessibility, Interactions, and Forms

## Role

Make interfaces usable with keyboard, screen readers, zoom, reduced motion, high contrast, touch, mouse, and imperfect input.

Target WCAG AA as the baseline. Prefer native HTML semantics and platform behavior before custom roles, scripts, or ARIA.

This skill decides when contrast is required and whether a pair fails. Measuring a rendered pair and changing colors belongs to `building-color-systems`. Text sizing and wrapping belong to `refining-typography`, error wording belongs to `writing-interface-copy`, and whether the layout leaves room for a target or a focus ring belongs to `building-responsive-layouts`. Where those skills are not installed, apply the rule here and note the gap.

## When to use

Use for:

- forms, inputs, validation, checkout, auth, onboarding, search, filters, settings, account recovery, and multi-step flows
- buttons, links, icon controls, menus, tabs, accordions, dialogs, drawers, toasts, live updates, drag/drop, and keyboard shortcuts
- accessibility reviews and remediation
- motion, focus, disabled, loading, and error state behavior

## Accessibility rules

### Contrast at WCAG 2.2 AA

- [Text and images of text](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html): at least 4.5:1, or 3:1 for large text (18pt, or 14pt bold, or equivalent). Incidental text, including inactive controls, and logotypes are exempt. A placeholder in an enabled input isn't exempt.
- [Non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html): require 3:1 against adjacent colors for visual cues needed to identify controls and states, and graphic parts needed to understand content. Exclude inactive controls, unmodified browser-determined controls and graphics whose particular presentation is essential. Don't require every decorative border to pass.

### Native first

- Use real buttons for actions and real links for navigation.
- Use form controls with associated labels.
- Use semantic headings, landmarks, lists, tables, and fieldsets when the structure calls for them.
- Add ARIA only when native semantics are insufficient; incorrect ARIA is worse than no ARIA.

### Keyboard and focus

- All functionality must be reachable and operable by keyboard.
- A held key repeats. Let arrow keys repeat, but fire a toggle, pick-up or submit once per press: when `event.repeat` is true, skip the action and still prevent the default. A native button repeats its click only for a held Enter: cancel that repeated keydown and keep the click handler.
- Focus order should match visual/task order.
- Style the focus-visible state rather than bare focus, so keyboard users get an indicator without forcing one onto every mouse click. Never remove the outline without a verified replacement.
- Focus indicators must be visible and high-contrast in both light and dark themes, checked against every adjacent color the indicator crosses.
- The OS can override your colors entirely. Under `forced-colors: active` — Windows High Contrast and equivalents — keep the default color adjustment, or name a system color such as `Highlight` so the indicator follows the user's palette. `forced-color-adjust: none` freezes the authored color and opts the control out of that override, so use it only where you have checked the control stays perceivable in that mode. A ring verified in light and dark themes says nothing about this one.
- Opening overlays should move focus to an appropriate element; closing overlays should restore focus to the trigger when practical.
- Modals mark background content inert and contain overscroll, so neither focus nor scroll leaks behind the overlay. The backdrop must also visibly recede — dimmed or blurred, not merely present — because a modal that only differs from the page behind it by elevation gives no cue that the rest of the interface stopped responding.
- Do not create keyboard traps. Dialogs may trap focus while open but must provide Escape and visible close behavior unless the flow is intentionally blocking. Where surfaces stack, Escape dismisses one layer per press, innermost first, so a menu inside a dialog closes the menu rather than discarding the dialog and the work in it.
- Sticky headers, footers, toasts, and overlays must not fully obscure focused elements.
- Where repeated navigation or chrome precedes the content, a skip link is the first focusable element on the page, so a keyboard user does not tab the whole header on every view.
- Give anchor targets scroll margin clearing any sticky header. Without it, following an in-page link parks the destination heading underneath the header, out of sight.

### Forms

- Labels stay adjacent to controls and are programmatically associated.
- Helper text belongs near the field it explains.
- Error messages must identify the problem and how to fix it.
- On submit failure, focus the first actionable error or provide a summary that links to fields.
- Mark invalid fields programmatically when possible.
- Accept forgiving input where practical and normalize internally.
- Do not force redundant re-entry across multi-step flows unless security or data freshness requires it.
- Never block paste. Users paste passwords and one-time codes, and blocking it breaks password managers rather than improving security.
- Keep submit enabled until the request starts, then disable it with a pending indicator. A submit button disabled until the form validates hides why it cannot be pressed.
- Native disabled and the ARIA disabled state are different tools and never belong on the same element. The native attribute removes the control from focus order entirely, which also means any tooltip explaining why it is unavailable can never be reached by keyboard or touch; the ARIA state only announces, leaving focus, behaviour, and styling to you. Reach for the native one when the control is genuinely inert, the ARIA one when the user still needs to discover why.
- Give each input a meaningful autocomplete token and name, and the input type and inputmode that summon the right keyboard. This is an accessibility affordance, not a convenience: it removes typing from users who find typing costly.
- Turn spellcheck off on emails, usernames, codes, and identifiers, where red squiggles flag correct input as wrong.
- A checkbox or radio and its label share one hit target, with no dead zone between them.
- Warn before discarding unsaved changes on navigation.
- Prefer a reversal window to a confirmation prompt where the action can be undone: perform it, announce it, and offer undo for long enough to notice and act. A prompt taxes every correct invocation to catch the rare wrong one, and is dismissed reflexively by exactly the users who most needed to read it. Reserve typed confirmation for actions that are genuinely irreversible, and make the reversal reachable by keyboard rather than only by a toast that times out.

### Targets and gestures

- Meet the WCAG 2.5.8 AA floor of a 24 by 24 CSS-pixel target, or qualify for one of its spacing, inline, equivalent-control, user-agent or essential-presentation exceptions. Aim higher on touch, around 44 by 44, where density permits.
- Extend a small control's hit area with a pseudo-element rather than growing the visible element, and never let extended hit areas overlap.
- Provide non-drag alternatives for drag-only interactions.
- Avoid tiny adjacent controls, especially in dense tables, toolbars, and overlays.
- Preserve page scroll and pinch zoom. On a custom horizontal drag, `touch-action: pan-y pinch-zoom` lets a vertical swipe scroll the page without changing the control. For ordinary taps, `manipulation` avoids the double-tap delay. Set the tap highlight deliberately.
- Gestures (drag, swipe, pinch, path) need a tap and keyboard alternative unless the gesture is genuinely essential.
- A drag that commits an action needs a stated commit threshold, and on release the element settles to a defined resting position rather than wherever the finger stopped. Below the threshold it returns to rest, so a hesitant drag is always cancellable.
- A press becomes a drag only after some travel; short of that it is still a click. A fingertip wobbles more than a mouse, so choose the distance by `pointerType`. About 3px for a mouse or pen and 10px for touch are starting points, not a standard.
- Track the pointer that began a single-pointer drag. A second finger must not take over. Handle release even outside the control. On `pointercancel`, premature `lostpointercapture` or window blur, abort without committing, even past the threshold. Every exit clears drag state and releases any capture still held; the next drag must work immediately.
- Suppress fling momentum on gestures that commit an action. Velocity deciding the outcome means a flick and a deliberate drag do different things, and the user cannot tell which they performed until it is done.
- Where a drag reveals several actions, stage them by distance rather than showing all at once, so the shallow gesture offers the common action and the deeper one is deliberate.
- Use autofocus sparingly: a single primary desktop input at most, and avoid it on mobile where it forces the keyboard open.

### Motion and feedback

- Motion should clarify cause, state, hierarchy, or continuity.
- A press must cancel when the pointer travels away before release, so a drag that starts on a button does not fire it, and a user who presses then thinks better of it can slide off to escape.
- Keep focus feedback subtle. It fires on every keyboard step, so motion sized for a deliberate click becomes disorienting when it repeats down a whole form.
- Content revealed on scroll must not depend on the reveal to exist. Anything gated on entering the viewport should already be in the document and readable if the animation never runs, since an observer that does not fire leaves it permanently invisible to search, assistive technology, and anyone whose reduced-motion setting cancelled the transition.
- Respect reduced-motion preferences. Remove or reduce nonessential motion and keep the resulting state clear with a static cue such as a label or icon.
- State, focus and cleanup must work even if motion never starts or is cancelled. A tiny duration can't guarantee `transitionend` or `animationend`. When a drawer closes without motion, release the background and restore focus immediately. If it reopens during an exit, the old completion must not close it again or steal focus.
- If using end events, match the current run, element, pseudo-element and expected property or animation. Child events bubble and properties finish separately. Don't consume a one-shot listener on the first unrelated event.
- Motion that autoplays longer than a few seconds beside other content needs a pause, stop, or hide control.
- Animations must stay interruptible and respond to input mid-flight; a user who acts again should not wait out the previous animation. Which technique delivers that, and how motion is shaped once these constraints are met, belong to `animating-interface-motion`.
- Provide immediate visual feedback for user actions.
- Long-running work needs progress, optimistic feedback, skeletons, or clear pending states; avoid leaving users unsure whether anything happened.

### Dynamic content

- Announce important async changes without stealing focus unless the user's next step requires it.
- Loading, empty, error, partial, and success states must be understandable without color alone.
- Toasts and banners should be reachable or mirrored in-page when they contain critical information.
- A live region must already be in the document before its text changes. Inserting the region and its message together is the most common reason an announcement never fires, because the assistive technology had nothing to watch.
- Default announcements to polite. Reserve the assertive level for something the user must act on now, since it interrupts whatever is being read mid-sentence.
- On a client-side route change, update the document title and move focus to the new view's heading or main landmark. Without it the page silently replaces itself while focus stays on a control that no longer exists.

## Multi-step flows

For long or multi-step flows:

- show the current step and remaining path,
- keep a stable summary of current choices,
- restore valid work on Back and make Cancel distinct,
- keep support copy local and brief,
- avoid promotional or off-task content.

Take non-default choices to review, go Back and change an earlier answer. Recheck dependent choices and explain what needs choosing again. If a venue change invalidates a seat, keep the contact preference and require a new seat. The summary and submission must reflect the revised choices.

## Manual test checklist

- Tab through the full flow.
- Activate all controls with Enter or Space as appropriate.
- Check visible focus in light and dark themes.
- Test at 200% zoom.
- Review screen-reader names for icon-only controls.
- Submit invalid forms and confirm focus/error behavior.
- Try the flow with reduced motion, then interrupt a transition. Check the final state, focus and next interaction in both cases.
- Confirm color is not the only state signal.

## Review output format

For each issue:

- user affected,
- failure mode,
- minimal fix,
- verification step.

## Anti-patterns

- Replacing native controls with custom roles before native semantics are exhausted.
- Using placeholder text as the only label or relying on color alone for errors.
- Shipping icon-only, disabled, loading, or destructive controls without accessible names and focus behavior.
- Adding ARIA to silence audits without testing keyboard and screen-reader semantics.
