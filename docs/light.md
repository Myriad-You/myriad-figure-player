# The figure's light

The light is a runtime setting, not part of a package: a host or a direction asks for one, and every player draws it
the same way. Nothing here changes how a figure is drawn when no light is asked for. This page is what each port
implements; `src/anime25drig/light.ts` is the reference, and `src/fixtures/lightConformance.json` holds the cases
every port checks itself against.

## 1. What is asked for (`FigureLight`)

Every part is optional. A part left out, or at strength 0, is not drawn.

| Field | Range | Default | Meaning |
|---|---|---|---|
| `angle` | −1e6…1e6, degrees | 135 | Where the light comes from on the canvas, counter-clockwise from the right with up positive: 90 is straight above, 135 the upper left. The modelled arm's own shading has its light at the upper left, so other angles disagree with it. |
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
| `atmosphere.color` | each 0…1 | [1, 0.75, 0.4] | One end of the lights' and motes' colours. |
| `atmosphere.accent` | each 0…1 | [0.72, 0.58, 1] | The other end; each light and mote lies somewhere between the two. |
| `atmosphere.seed` | −2³¹…2³¹−1, truncated toward 0 | 1 | Which layout. |

Colours are as the canvas holds them (sRGB, not linear).

**Resolving** (`resolveFigureLight`): a value that is not a finite number is its default; a number is clamped to its
range; a colour that is not an array of three is its default, and each channel is resolved on its own. `null`, or
anything that is not an object, resolves to all off. The angle becomes the unit vector toward the light with y down:
`towardX = cos(angle)`, `towardY = −sin(angle)`, each exactly 0 when its magnitude is below 1e−12. Resolving never
fails.

**Presets** (`FIGURE_LIGHT_PRESETS`): `backlight`, `warm`, `cool` and `atmosphere`. They are meant to be
seen at the size of a card: the rim at 0.8, 0.008 wide, a little way round (wrap 0.35), the glow at 0.3 over 0.03, a
grade of 0.3 (`warm` and `cool` only), the atmosphere at 0.8. Away from the outline only the grade changes the figure.
A direction picks among them; a host may pass its own.

## 2. Easing

The light drawn eases toward the one asked for as the stage ticks (`easeFigureLight`, with each tick's seconds `dt`
clamped to 0…0.1), by `share = 1 − exp(−dt / 1.2)`. Redrawing without a tick (a shown pose, a resize) draws the light as
it is. Asking with `immediate` takes it at once; either way it is drawn with the next tick or redraw.

- Strengths (`rim.strength`, `glow.strength`, `grade.amount`, `bokeh`, `dust`) move by `share`; one going to 0 that
  falls below 0.001 becomes exactly 0.
- A part's sizes and colours: while its strength now is 0 they take the target's at once (a part switched on starts in
  its own colour); while its asked strength is 0 they stay (a part fading out only dims); otherwise they move by
  `share`. The atmosphere's colours go by the larger of `bokeh` and `dust`, now and asked.
- The direction: while the light now is all off it takes the target's at once; while the light asked is all off it
  stays (a light fading out does not turn); otherwise it turns by `share` of the shorter arc.
- The seed is never eased: it stays while the atmosphere fades out (asked `bokeh` and `dust` both 0 while either is
  above 0 now), so a fading layout only dims, and is otherwise taken at once.

Sizes, colours and the direction are eased before the strengths of the same step, from the strengths as they were.

## 3. The atmosphere's layout (`figureAtmosphere`)

The random stream is mulberry32 seeded with the seed (`figureLightRandom`). For `time` seconds (the time of the frame
drawn: the stage's, or a shown pose's), 6 lights and then 24 motes, each drawing its numbers from the stream in this
order:

- Light: `pick` (left side if below 0.5), `across` (×0.3, and +0.7 on the right side), `height` (×0.55), `drift`
  (0.003 + ×0.004), `sway` (×2π), `breath` (0.05 + ×0.07), `radius` (0.04 + ×0.06), `bright` (0.3 + 0.7·u² for
  the draw u), `hue`. x = wrapPast(across + 0.015·sin(0.11·time + sway), 2·radius), y = wrapPast(height − time·drift,
  radius), alpha = bright·(0.75 + 0.25·sin(2π·breath·time + sway)).
- Mote: `x0`, `y0`, `rise` (0.008 + ×0.012), `sway` (×2π), `twinkle` (0.15 + ×0.35), `radius` (0.0025 + ×0.0025),
  `hue`. x = wrapPast(x0 + 0.02·sin(0.23·time + sway), 2·radius), y = wrapPast(y0 − time·rise, radius), alpha =
  0.5 + 0.5·sin(2π·twinkle·time + sway).

`wrapPast(v, m)` wraps `v` into −m…1 + m: with `span = 1 + 2m` and `t = (v + m) / span`, it is
`(t − floor(t))·span − m`. x wraps with `m = 2·radius`, y with `m = radius`. So a spot leaves wholly past one edge
before it comes back at the other (across, for a canvas up to twice as tall as wide). x is a share of
the canvas width, y of its height (down), radius of its height.

Each pixel's atmosphere (`figureAtmosphereBehind`), premultiplied, starts clear (0, 0, 0, 0). With `d` a spot's
distance from the pixel over its radius (both in pixels), `smoothstep` as in GLSL, and each spot's colour
`c = mix(atmosphere.color, atmosphere.accent, hue)`, each spot of coverage `s` is laid over it in turn:
`rgb = c·s + rgb·(1 − s)`, `a = s + a·(1 − s)`. While `bokeh` > 0, each light in order, with
`s = alpha·bokeh·0.7·(1 − smoothstep(0.35, 1, d))·(0.85 + 0.15·smoothstep(0.55, 0.95, d))`; then while `dust` > 0,
each mote in order, with `s = alpha·dust·(1 − smoothstep(0, 1, d))`.

## 4. The lit pixel (`figureLightPixel`)

The figure is drawn as without a light. Its finished frame is then lit, pixel by pixel, from:

- `figure`: the frame's pixel, premultiplied (r, g, b, a);
- `toward`: the frame's coverage blurred over about the rim's width, at the point a rim's width (`rim.width` × the
  canvas height, in pixels) from the pixel toward the light;
- `near`: the same blurred coverage at the pixel;
- `far`: the coverage blurred over about the glow's radius, at the pixel;
- `wide`: the coverage blurred widely (the reference player's mip level 6, about 64 pixels), at the pixel;
- `behind`: the atmosphere at the pixel (§3); (0, 0, 0, 0) while `bokeh` and `dust` are both 0, when `wide` does not
  matter either.

With `straight = figure.rgb / figure.a` (0 where `a` is 0):

1. Grade, while `grade.amount` > 0: `tinted = straight × grade.color`, scaled by `luma(straight) / luma(tinted)` (by 1
   when `luma(tinted)` ≤ 1e−4), each channel at most 1; `straight += (tinted − straight) × grade.amount`. `luma` uses
   the Rec. 709 weights (0.2126, 0.7152, 0.0722).
2. Rim, while `rim.strength` > 0: `facing = 1 − toward`, `around = clamp(2·(1 − near), 0, 1)`,
   `rim = rim.strength × (facing + (around − facing) × rim.wrap)`; each channel
   `straight = 1 − (1 − straight) × (1 − rim.color × rim)`, a screen, so it never darkens.
3. `glow = glow.strength × far × (1 − a)`, `under = (1 − glow) × (1 − min(1, 2·wide))`: the atmosphere keeps its
   distance from the outline.
4. The result, premultiplied: rgb = `straight × a + (glow.color × glow + behind.rgb × under) × (1 − a)`,
   a = `a + (glow + behind.a × under) × (1 − a)`.

So where the figure is opaque and more than a rim's width from its outline, only the grade changes it. The rim reaches
a rim's width in from the outline; a translucent part with nothing behind it on the canvas counts as outline there.
The glow and the atmosphere lie only where the figure does not cover.

## 5. How the reference player draws it

`FigureLighting` (`src/anime25drig/lightPass.ts`), at the end of every drawn frame (`drawFrame`), the live figure's and
a shown pose's alike:

1. The frame is resolved out of the multisampled canvas into a texture of the canvas's size (`blitFramebuffer`), with
   up to seven mip levels (fewer for a canvas under 64 pixels), clamped at the edges (a figure cut off by the canvas has no rim along the cut), and mipmapped.
2. One full-canvas triangle draws §4 over the canvas, blending off. The blurred coverage is four taps half a texel
   apart at mip level `clamp(log2(pixels) − 1, 0, 6)`, for `pixels` the rim's width or the glow's radius in buffer
   pixels; `toward` is taken that many pixels toward the light. `wide` is one sample at the last level.
3. Blending is left on, premultiplied over, as the figure's own drawing expects.

While no light is asked for, or once one has eased out to all off, it compiles, allocates and sends nothing, so a
figure without a light is drawn to the byte as before. Its copy of the frame is let go when the light is off. A
shader that fails to link leaves the figure unlit; a copy that cannot be made leaves it unlit until the canvas's size
changes.

Measured on an Apple M4 (Chrome, canvas 1073×1430): about 0.03 ms of CPU a frame for a rim and glow, 0.09 ms with the
atmosphere; about 1 ms more GPU time a frame for a rim and glow, about 2.3 ms with the atmosphere's 30 spots (timer
queries and synchronised frames, noisy).

## 6. Ports

A port resolves, eases and lays out exactly as above (the conformance cases to within 1e−6) and draws §4 in its own
shader (to within 1/255 of the cases' `lit`). How it blurs coverage is its own, so long as the blur reaches about the
rim's width and the glow's radius. On a display that adds light to the room, where black is clear, a port may leave
the glow and the atmosphere out; the rim and the grade still apply.
