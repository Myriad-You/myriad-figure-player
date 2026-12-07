# The figure's light

The light is a runtime setting, not part of a package: a host or a direction asks for one, and every player draws it
the same way. Nothing here changes how a figure is drawn when no light is asked for. This page is what each port
implements; `src/anime25drig/light.ts` is the reference, and `src/fixtures/lightConformance.json` holds the cases
every port checks itself against.

## 1. What is asked for (`FigureLight`)

Every part is optional. A part left out, or at strength 0, is not drawn.

| Field | Range | Default | Meaning |
|---|---|---|---|
| `angle` | any finite number, degrees | 135 | Where the light comes from on the canvas, counter-clockwise from the right with up positive: 90 is straight above, 135 the upper left. The modelled arm's own shading has its light at the upper left, so other angles disagree with it. |
| `rim.strength` | 0…1 | 0 | A rim on the outline on the side toward the light. |
| `rim.width` | 0.001…0.02 | 0.004 | How far in from the outline the rim reaches, as a share of the canvas height. |
| `rim.wrap` | 0…1 | 0.3 | How much of the rim goes all round the outline rather than only on the light's side. |
| `rim.color` | each 0…1 | [1, 0.96, 0.9] | |
| `glow.strength` | 0…1 | 0 | A faint glow just outside the outline. |
| `glow.radius` | 0.002…0.05 | 0.015 | How far out, as a share of the canvas height. |
| `glow.color` | each 0…1 | [1, 0.96, 0.9] | |
| `grade.amount` | 0…1 | 0 | The whole figure toward `grade.color`, its lightness kept. |
| `grade.color` | each 0…1 | [1, 1, 1] | |
| `atmosphere.bokeh` | 0…1 | 0 | Out-of-focus lights behind the figure. |
| `atmosphere.dust` | 0…1 | 0 | Drifting motes behind the figure. |
| `atmosphere.color` | each 0…1 | [1, 0.96, 0.9] | |
| `atmosphere.seed` | integer (truncated toward 0) | 1 | Which layout. |

Colours are as the canvas holds them (sRGB, not linear).

**Resolving** (`resolveFigureLight`): a value that is not a finite number is its default; a number is clamped to its
range; a colour that is not an array of three is its default, and each channel is resolved on its own. `null`, or
anything that is not an object, resolves to all off. The angle becomes the unit vector toward the light with y down:
`towardX = cos(angle)`, `towardY = −sin(angle)`, each exactly 0 when its magnitude is below 1e−12. Resolving never
fails.

**Presets** (`FIGURE_LIGHT_PRESETS`): `backlight`, `warm`, `cool` and `atmosphere`. They are restrained on purpose: the
rim at 0.35, the glow at 0.12, a grade of at most 0.06. A direction picks among them; a host may pass its own.

## 2. Easing

A newly asked light is eased toward from the one drawn (`easeFigureLight`), with each drawn frame's seconds `dt`
clamped to 0…0.1, by `share = 1 − exp(−dt / 1.2)`:

- Strengths (`rim.strength`, `glow.strength`, `grade.amount`, `bokeh`, `dust`) move by `share`; one going to 0 that
  falls below 0.001 becomes exactly 0.
- Sizes and colours move by `share` too, but one whose strength is 0 right now takes its target at once, so a part
  switched on starts in its own colour. The atmosphere's colour goes by the larger of `bokeh` and `dust`.
- The direction turns by `share` of the shorter arc. When the light now drawn is all off it takes the target's at once.
- The seed is taken at once.

Sizes and colours are eased before the strengths of the same step. Asking with `immediate` takes the light at once.

## 3. The atmosphere's layout (`figureAtmosphere`)

The random stream is mulberry32 seeded with the seed (`figureLightRandom`). For `time` seconds (the stage's own time),
10 lights and then 18 motes, each drawing its numbers from the stream in this order:

- Light: `pick` (left side if below 0.5), `across` (×0.32, and +0.68 on the right side), `height` (×0.85), `drift`
  (0.004 + ×0.006), `sway` (×2π), `breath` (0.05 + ×0.07), `radius` (0.025 + ×0.045), `bright` (0.35 + ×0.65).
  x = wrap(across + 0.015·sin(0.11·time + sway)), y = wrap(height − time·drift), alpha =
  bright·(0.75 + 0.25·sin(2π·breath·time + sway)).
- Mote: `x0`, `y0`, `rise` (0.008 + ×0.012), `sway` (×2π), `twinkle` (0.15 + ×0.35), `radius` (0.0012 + ×0.0016).
  x = wrap(x0 + 0.02·sin(0.23·time + sway)), y = wrap(y0 − time·rise), alpha = 0.5 + 0.5·sin(2π·twinkle·time + sway).

`wrap(v) = v − floor(v)`. x is a share of the canvas width, y of its height (down), radius of its height.

Each pixel's atmosphere (`figureAtmosphereBehind`), with `d` the distance to a spot's centre over its radius (both in
pixels) and `smoothstep` as in GLSL: `clear` starts at 1; while `bokeh` > 0, each light multiplies it by
`1 − alpha·bokeh·0.35·(1 − smoothstep(0.82, 1, d))·(0.55 + 0.45·smoothstep(0.55, 0.95, d))`; while `dust` > 0, each
mote by `1 − alpha·dust·0.8·(1 − smoothstep(0, 1, d))`. Its coverage is `1 − clear`, its colour premultiplied
`atmosphere.color × coverage`.

## 4. The lit pixel (`figureLightPixel`)

The figure is drawn as without a light. Its finished frame is then lit, pixel by pixel, from:

- `figure`: the frame's pixel, premultiplied (r, g, b, a);
- `toward`: the frame's coverage blurred over about the rim's width, at the point a rim's width (`rim.width` × the
  canvas height, in pixels) from the pixel toward the light;
- `near`: the same blurred coverage at the pixel;
- `far`: the coverage blurred over about the glow's radius, at the pixel;
- `behind`: the atmosphere at the pixel (§3).

With `straight = figure.rgb / figure.a` (0 where `a` is 0):

1. Grade, while `grade.amount` > 0: `tinted = straight × grade.color`, scaled by `luma(straight) / luma(tinted)` (by 1
   when `luma(tinted)` ≤ 1e−4), each channel at most 1; `straight += (tinted − straight) × grade.amount`. `luma` uses
   the Rec. 709 weights (0.2126, 0.7152, 0.0722).
2. Rim, while `rim.strength` > 0: `facing = 1 − toward`, `around = clamp(2·(1 − near), 0, 1)`,
   `rim = rim.strength × (facing + (around − facing) × rim.wrap)`; each channel
   `straight = 1 − (1 − straight) × (1 − rim.color × rim)`, a screen, so it never darkens.
3. `glow = glow.strength × far × (1 − a)`, `under = 1 − glow`.
4. The result, premultiplied: rgb = `straight × a + (glow.color × glow + behind.rgb × under) × (1 − a)`,
   a = `a + (glow + behind.a × under) × (1 − a)`.

So the figure's inside is changed only by the grade; the rim reaches only a rim's width in from the outline; the glow
and the atmosphere lie only where the figure does not cover.

## 5. How the reference player draws it

`FigureLighting` (`src/anime25drig/lightPass.ts`), at the end of every drawn frame (`drawFrame`), the live figure's and
a shown pose's alike:

1. The frame is resolved out of the multisampled canvas into a texture of the canvas's size (`blitFramebuffer`), with
   seven mip levels, clamped at the edges (a figure cut off by the canvas has no rim along the cut), and mipmapped.
2. One full-canvas triangle draws §4 over the canvas, blending off. The blurred coverage is four taps half a texel
   apart at mip level `clamp(log2(pixels) − 1, 0, 6)`, for `pixels` the rim's width or the glow's radius in buffer
   pixels; `toward` is taken that many pixels toward the light.
3. Blending is left on, premultiplied over, as the figure's own drawing expects.

While no light is asked for, or once one has eased out to all off, it compiles, allocates and sends nothing, so a
figure without a light is drawn to the byte as before. Its copy of the frame is let go when the light is off. A
shader that fails to link leaves the figure unlit.

Measured on an Apple M4 (Chrome, canvas 1073×1430): about 0.03 ms of CPU a frame for a rim and glow, 0.09 ms with the
atmosphere; about 0.8 ms more GPU time a frame (timer queries).

## 6. Ports

A port resolves, eases and lays out exactly as above (the conformance cases to within 1e−6) and draws §4 in its own
shader (to within 1/255 of the cases' `lit`). How it blurs coverage is its own, so long as the blur reaches about the
rim's width and the glow's radius. On a display that adds light to the room, where black is clear, a port may leave
the glow and the atmosphere out; the rim and the grade still apply.
