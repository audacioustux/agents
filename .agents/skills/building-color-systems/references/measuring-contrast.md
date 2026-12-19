> Adapted from [jakubkrehel/skills](https://github.com/jakubkrehel/skills) (MIT). Maintained independently in audacioustux/agents.

# Measuring contrast

This file covers measuring a rendered pair and, on request, changing it. Whether a given pair is required to pass a contrast threshold at all is a `building-accessible-interfaces` decision, not this skill's.

Contrast is measured between a foreground (text, an icon, a UI element) and the background it actually renders against - usually the nearest ancestor that paints one. Identify that background first; measuring against the page background when the element sits on a card gives the wrong answer.

**Report, do not repaint.** When a check fails, report the pair, its measured value, and the threshold it misses, then leave the colors unchanged - they are a design decision. Apply a fix only when asked.

## APCA thresholds

APCA (Accessible Perceptual Contrast Algorithm) offers a supplementary estimate, not a conformance test. For pairs subject to WCAG AA, meet the applicable ratio first. These Lc (Lightness Contrast) values are design heuristics, simplified from a font-size and weight lookup:

| Content type | Minimum | Preferred |
| --- | --- | --- |
| Body text (columns or blocks) | Lc 75 | Lc 90 |
| Non-body text (labels, headlines) | Lc 60 | Lc 75 |
| Large text (≥36px) | Lc 45 | Lc 60 |
| UI components | Lc 30 | n/a |

Lc 30 is also APCA's minimum for disabled and placeholder text. The floor for a non-text element to be discernible at all is Lc 15.

Lc is signed: positive means dark text on a light background, negative means light text on a dark background. Compare the absolute value against the threshold.

## WCAG 2 thresholds

For a WCAG verdict, compare the **unrounded** ratio with the applicable threshold. A reported 4.5:1 that was computed as 4.499:1 fails for normal text. Lc cannot change the verdict in either direction.

| Content type | AA | AAA |
| --- | --- | --- |
| Normal text | 4.5:1 | 7:1 |
| Large text (at least 18pt, or 14pt bold) | 3:1 | 4.5:1 |
| UI components and graphical objects | 3:1 | n/a |

Use [WCAG's large-scale definition](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html#dfn-large-scale), including equivalent sizes for CJK fonts. In CSS, `72pt = 96px`, so 18pt is 24px and **14pt is 56/3 px**. Don't round the cutoff: 18.6px bold is still normal text.

If reporting both, separate the WCAG verdict from any APCA concern. A low Lc suggests a readability check at the actual font size and weight; it doesn't establish that users can't read the text.

## Fixing a failing pair, on request

Change lightness first - it is the channel contrast actually responds to. Hue and saturation move the measured value far less, so fixing contrast by changing hue is wasted effort.

Move the foreground away from the background in perceived lightness, holding hue and saturation, then remeasure:

```css
/* Failing: text too close to its background in lightness (Lc ~50) */
color: #7d93b0;
background: #eef2f7;

/* Fixed: darker text, same hue (Lc ~90) */
color: #2b3a4f;
background: #eef2f7;
```

Two constraints on the fix:

- **Mid-lightness backgrounds cap what is achievable.** On a background near 75% perceived lightness, even pure black text reaches only about Lc 60. Body text needs a background near one extreme, so a mid-range background is usually the thing that has to change.
- **Pushing lightness can push a color out of gamut.** Reduce saturation as needed to keep it renderable.

Always remeasure after changing a value - never assume a fix landed.

## Quick approximations

Useful for a first pass only; verify by measuring before reporting a result.

For body text targeting |Lc| >= 75:

- Light background (above ~90% perceived lightness): foreground below ~35%.
- Dark background (below ~25% perceived lightness): foreground above ~90%.

The gap is asymmetric because APCA is polarity-aware - mirrored pairs do not score identically, which is why a pair passing in light mode can fail in dark.

**Light or dark text?** Measure both candidates against the actual background with the required metric. An OKLCH lightness cutoff can't stand in for a WCAG ratio, and APCA can prefer a different foreground.

## What to check

- **Every pair, in every appearance.** A pair passing in light mode can fail in dark; the palettes are not mirror images of each other.
- **Translucent surfaces.** A color on a blurred or overlaid header shifts with whatever scrolls behind it. Test against the lightest and darkest content it can sit over, or make the surface opaque enough that the shift cannot break the pair.
- **Computed colors.** Color-mix and relative-color functions, and opacity modifiers, all resolve at render time - measure the rendered result, not the declaration.
- **Text over images.** There is no single background color. Measure the worst region, or guarantee one with a scrim.
