> Adapted from [jakubkrehel/skills](https://github.com/jakubkrehel/skills) (MIT). Maintained independently in audacioustux/agents.

# Color notation, conversion, and gamut

Every rule in the main skill is stated perceptually and holds regardless of the notation a value is written in. This file covers picking a notation, converting between them, and what happens at the edge of a display's gamut.

## Choosing a notation

| Notation | Good for | Weakness |
| --- | --- | --- |
| Hex | Universal support, compact, what design tools hand you | Opaque - no channel is readable or editable by hand |
| `rgb()` | Same reach as hex, readable alpha | Channels do not correspond to anything a designer thinks in |
| `hsl()` | Channels look like design controls | Lightness is not perceptual and hue drifts across a ramp; a ramp built by varying `hsl()` lightness bunches at one end and shifts hue |
| A perceptually uniform notation (e.g. `oklch()`) | Perceptually even lightness, stable hue, predictable ramps | Newer baseline - a legacy browser matrix needs a fallback |

Match whatever the project already uses; notation choice is not itself a defect. For a genuinely new color system, a perceptually uniform notation is the best default, because even lightness steps stay even and a fixed hue stays fixed.

```css
oklch(L C H)          /* lightness 0-1, chroma 0-~0.4, hue 0-360 */
oklch(L C H / alpha)  /* alpha uses a slash, never a comma */
```

## Converting

Convert when the user asks, when a migration is already in scope, or when the project is standardizing on one notation and a value is the straggler. Never convert an isolated value in a project that deliberately uses something else, and never convert just because this skill loaded.

When conversion is in scope, change the values and nothing else:

- Leave CSS-level keywords alone: `currentColor`, `inherit`, `transparent`, `initial`, `unset`.
- Leave gradient interpolation methods alone; convert only the color stops inside them.
- Leave colors in third-party configs that expect a specific format.
- Preserve comments and formatting.

Bulk conversion is a migration, not cleanup - it shifts every rendered color by a rounding margin and touches files nobody asked about. Treat it as the task, not a side effect of something else.

## Gamut

Display P3 includes sRGB, not the reverse. On an sRGB display, distinguish two cases:

- A supported P3 declaration that wins the cascade is gamut-mapped for display. Distinct steps can end up looking alike.
- A P3 declaration **only inside** a nonmatching `@media (color-gamut: p3)` never enters the cascade. Without a base declaration, another style, inheritance or the initial value determines the result. There is no P3 value to map.

To control the result, reduce chroma at each step's hue and lightness until it fits sRGB. Check the rendered distinctions, then layer in P3:

```css
.accent {
  background: #3b82f6;
}

@media (color-gamut: p3) {
  .accent {
    background: oklch(0.62 0.24 259);
  }
}
```

`color-gamut` tests the approximate gamut of the browser and output device. `@supports` tests support for the declaration instead. If older browsers don't recognize the notation, supply a value they understand:

```css
.accent {
  background: #3b82f6;
}

@supports (color: oklch(0 0 0)) {
  .accent {
    background: oklch(0.623083 0.188015 259.8145);
  }
}
```

Check the project's actual browser matrix before adding this layer - on a modern baseline it is dead weight.

## Computed color functions

Color-mixing and relative-color functions (deriving one color from another, adjusting a single channel of an existing color) all resolve at render time. Their output cannot be contrast-checked from the declaration; measure the rendered result instead. Keep generated values out of the token layer where possible, since a color defined by several chained derivations is not inspectable in a design tool.
