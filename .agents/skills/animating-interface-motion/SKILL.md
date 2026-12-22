---
name: animating-interface-motion
description: Use when adding, tuning, or reviewing interface motion — entrances, exits, transitions between states, how a drag tracks and settles, and whether an interaction should animate at all. Stack-agnostic.
uses:
  - name: building-accessible-interfaces
    source: audacioustux/agents
---

# Animating Interface Motion

## Role

Decide whether motion earns its place, and shape the motion that does.

`building-accessible-interfaces` owns gesture cancellation, action thresholds,
reduced motion, interruptibility, pause controls and non-motion cues. Those
constraints take priority here. Even without that skill, abort cancelled input
without committing and keep the result clear when nonessential motion is removed.

## When to use

Use for:

- entrance and exit animation on any element
- transitions between two states of the same element
- deciding whether an interaction should animate at all
- reviewing motion that feels sluggish, busy, or unmotivated

## Whether to animate

Motion should clarify cause, state, hierarchy, or continuity. Motion that
communicates none of those is decoration, and decoration is paid for on every
interaction that carries it.

Frequency decides whether to animate at all. A duration that reads as polish on a
once-a-session action becomes a tax on one performed hundreds of times a day: a 300ms
menu opened 200 times costs a minute daily, and the user waits on every one. Animate
the rare and consequential; let the high-frequency path be instant, or animate only
its exit where that keeps the surface feeling settled.

When in doubt, cut the duration rather than the clarity. A fast animation that reads
beats a slow one that impresses.

## Continuity

An element that persists across a state change should move, not disappear and
reappear. The same identity in both states is what tells the user this is the thing
they were already looking at.

Give that identity to exactly one element per state. Two claimants leave the
transition no single thing to travel between, and it collapses into a jump.

Continuity and entrance are mutually exclusive for the same element. Something moving
between two positions must not also be running an enter or exit, or it fades while it
travels and reads as two objects rather than one. Let the persisting element move, and
let only the surrounding content fade.

## Entrances and exits

Stagger a composite entrance instead of animating one large block. Animate the
heading, body, and actions as separate pieces a short beat apart, so the eye is led
through the content in reading order rather than meeting all of it at once.

Exits should be quieter than entrances. An element leaving does not need the attention
one arriving does, so let fade and softening carry most of a dismissal rather than
travelling the full distance back out.

Direction of easing follows direction of travel. An element entering decelerates into
place, starting fast and settling; an element leaving accelerates away, starting at
rest and departing at speed. Material has specified this split across all three of its
versions, with the reason that a dismissal needs less attention than whatever the user
is doing next, and the same reasoning makes an exit shorter than its entrance.

No published source gives an empirical basis for any specific duration. Material
publishes concrete values — a token scale from 50ms upward — but they are vendor
convention, and each revision has removed more of the prose that once justified them;
Apple publishes no figure at all. The response-time limits often quoted here — a tenth
of a second for instantaneous, one second for unbroken flow — are latency budgets for
the system to begin responding, not durations for the motion that follows. Adopt a
vendor scale or declare your own, state it once as tokens, and scale with the distance
travelled rather than deriving a number from perception research that measured
something else.

## Dragging and settling

**Decide what release means before choosing a curve.** A throw can choose
where a floating panel lands. It must never decide whether a swipe archives a
message. For an action, set the distance threshold before the drag and
commit only on release at or beyond it. A short flick returns to rest,
however fast it was. For precise placement such
as scrubbing to a frame, stop at the selected value.

When a drag takes over, read the position on screen before stopping the old
animation. Hold it there and start fresh tracking. In one coordinate system,
add pointer displacement since pickup to that position. Within bounds, follow
the pointer directly, without easing each update.

For example, catch a panel heading for 300 when its left edge is at 140 and
the pointer is at 175. The edge stays at 140. Move the pointer to 155 and
the edge follows to 120, still 35 from the pointer. For a throwable panel,
use recent signed travel over time to estimate where it would coast. Choose
the nearest allowed dock to that estimate. Start the spring **at 120**, not
at the estimate, with the panel's release velocity in the spring's units.

| Symptom | Remedy |
| --- | --- |
| A flick still launches after a stationary hold | Age the samples through release. Treat a pause as zero velocity. |
| The panel speeds up as the finger lifts past a soft edge | Resist only the excess travel. Return to a valid stop using the displayed position and signed velocity, not the finger's. |
| Catching that return moves the panel before the pointer moves | Undo the resistance mapping to recover the drag origin before applying it again. |
| A slider bounces past a strict limit | Clamp throughout and discard outward velocity at the limit. |

## Technique

Reverse the interaction halfway through. The element should head towards the new
state from where it is, without waiting, jumping or restarting. CSS transitions
retarget automatically. A class toggle works: it's the change in computed values
that matters. If a property snaps, check that the same element survived, that
its values can interpolate and that the transition still applies in that direction.
A one-shot keyframe sequence won't retarget by itself, but a controlled animation
can reverse playback from its current position.

`document.startViewTransition()` does not retarget. While one runs, its overlay
takes the pointer, so by default a second click is lost. From the keyboard, or with
pointer events passed through, a second start skips the first to its end and the
element jumps. Keep it for changes of page or view. For a tab underline, or anything
people click in quick succession, move one persistent element with a CSS transition.

A timed transition can preserve position but change speed abruptly. Keep
linear motion for something representing elapsed time.

If a theme change sets every colour, border and shadow transitioning at once,
suppress just the palette transitions. Give them separate timing, zero both
**duration and delay** for the swap and restore them once the new styles have
taken effect. A global `transition: none` cancels unrelated transitions. Finishing
them all early also causes a jump. Switch themes halfway through opening a drawer:
the palette should switch immediately and the drawer should keep moving.

Keep the hover target still. Resizing a card reflows its neighbours, but even a
transform that leaves layout alone can move the link out from under the pointer:
hover ends, the link returns, and the cycle repeats. Deepen the shadow or lift a
child inside the stationary link. Clip the moving surface or keep purely decorative
layers out of hit testing so they cannot steal a neighbour's clicks.

Scrolling slides content under a mouse that hasn't moved, and the browser can report
it as entering the item now beneath it. Open a hover card or reveal only once the
pointer's own coordinates have changed, then open what is under it on that first real
move. Keyboard focus still opens it.

For motion tied to scrolling, `animation-timeline: scroll()` tracks a scroller's
progress and `view()` tracks an element's passage through the viewport. Neither
requires a script to measure every scroll, nor guarantees off-main-thread work.
Gate the effect with `@supports` for the timeline used, not a browser name. Make
the un-animated state the readable one. That holds for every reveal, scroll-driven or
not: an element whose base styles hide it, waiting for an entrance to show it, stays
hidden whenever the trigger does not fire. The base styles carry the visible resting
state, which is also the fallback, and the entrance animates from a temporary hidden
or offset start state to that resting state. The reduced-motion obligation is external to this
feature — the scroll-animations spec's normative text imposes none — and scroll-triggered
decoration is exactly the non-essential motion WCAG names, parallax included.

## Review checklist

- Does each animation clarify cause, state, hierarchy, or continuity?
- Is anything on a high-frequency path animated that should be instant?
- Does a persisting element move, rather than vanishing and returning?
- Is any element running a continuity move and an entrance at once?
- Can every interactive animation be interrupted by a new intent?
- Does each property interpolate in both directions, including during an interruption?
- Does an entrance decelerate and its exit accelerate, or do both share one curve?
- Park the pointer just inside the edge the lift moves away from. Does hover hold,
  does a click still land, and do the neighbours keep their space and hit areas?
- Is scroll-linked motion driven by a scroll timeline, and readable where unsupported?

## Anti-patterns

- Animating a menu, tooltip, or toggle that opens hundreds of times a day.
- Two elements claiming the same continuity identity in one state.
- An exit that mirrors its entrance at full strength.
- A second click that waits out the first animation or replays it from the start.
- A duration justified by the hundred-millisecond response-time limit, which measures
  when the system starts responding rather than how long the motion runs.
- Growing a card's width or height on hover, reflowing its neighbours under the cursor.
- Parallax or scroll reveals hand-rolled on a scroll listener with no reduced-motion path.
- Motion added because a surface looked static, with no state change to explain. The
  same entrance on every section, so the page reveals itself piece by piece as it
  scrolls, is the common form.
