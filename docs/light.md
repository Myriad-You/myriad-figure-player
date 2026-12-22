# The figure's light

The light is a runtime setting, not part of a package: a host or a direction asks for one, and every player draws it
the same way. Nothing here changes how a figure is drawn when no light is asked for. This page is what each port
implements; `src/light/light.ts` is the reference, and `src/fixtures/lightConformance.json` holds the cases
every port checks itself against.

## 1. What is asked for (`FigureLight`)

Every part is optional. A part left out, or at strength 0 (for the key, `strength` and `shadow` both 0), is not drawn.

| Field | Range | Default | Meaning |
|---|---|---|---|
| `angle` | −1e6…1e6, degrees | 135 | Where the light comes from on the canvas, counter-clockwise from the right with up positive: 90 is straight above, 135 the upper left. The modelled arm's own shading has its light at the upper left, so other angles disagree with it. |
| `key.strength` | 0…1 | 0 | The figure itself lit: its side toward the light brighter, in `key.color`. |
| `key.color` | each 0…1 | [1, 0.9, 0.75] | |
| `key.shadow` | 0…1 | 0 | Its far side darker, toward `key.shadowColor`. |
| `key.shadowColor` | each 0…1 | [0.45, 0.45, 0.8] | |
| `key.spread` | 0…3 | 1.4 | How soon across the canvas the figure goes from shade to light. |
| `key.round` | 0…1 | 0.9 | How much its outline rounds it: near an outline facing the light lighter, near one facing away darker. |
| `key.cel` | 0…1 | 0 | How far its shading falls into flat bands, as cel painting does, rather than grading smoothly. |
| `cast.strength` | 0…1 | 0 | Shadows the figure's parts cast on one another, moving with the light. Only with a key light and a light atlas (§7). |
| `cast.reach` | 0.005…0.1 | 0.02 | How far a shadow reaches, as a share of the canvas height. |
| `cast.rise` | 0…0.5 | 0.1 | How fast the light climbs away from the surface: higher keeps shadows close to what casts them. |
| `cast.hair` | 0…1 | 0 | The hair's shadow on the skin under it, drawn its own way: the hair's shape moved a little from the light, in one tone, thinning out. |
| `cast.hairReach` | 0.003…0.06 | 0.011 | How far it is moved, as a share of the canvas height. |
| `cast.hairColor` | each 0…1 | [0.9, 0.68, 0.7] | What the skin is multiplied by in it. |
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

**Presets** (`FIGURE_LIGHT_PRESETS`), meant to be seen at the size of a card, all lit from the upper left and all
with the rim at 0.8, 0.008 wide, a little way round (wrap 0.35), and the glow at 0.3 over 0.03:

- `backlight`: the outline only. `warm` and `cool` add a grade of 0.3; `atmosphere` adds lights and motes at 0.8.
- `lit` and `dramatic` light the figure itself in warm white with a violet shade, gently (key 0.35, shadow 0.45) and
  strongly (0.5, 0.65).
- `sunset` lights it orange with a blue shade and a warm grade; `stage` lights it cold blue with a cool grade.
- These four also ask for cast shadows (0.35 over 0.02, rise 0.1) and the hair's shadow (0.8), which show only where
  the package has a light atlas.

A direction picks among them; a host may pass its own. The same eight by name in Rust (`light::preset`) and Swift
(`RigFigureLight.Preset`), held to `rust/fixtures/light-presets.json` (`rust/scripts/light-presets.ts`).

## 2. Easing

The light drawn eases toward the one asked for as the stage ticks (`easeFigureLight`, with each tick's seconds `dt`
clamped to 0…0.1), by `share = 1 − exp(−dt / 1.2)`. Redrawing without a tick (a shown pose, a resize) draws the light as
it is. Asking with `immediate` takes it at once; either way it is drawn with the next tick or redraw.

- Strengths (`key.strength`, `key.shadow`, `rim.strength`, `glow.strength`, `grade.amount`, `bokeh`, `dust`) move by
  `share`; one going to 0 that
  falls below 0.001 becomes exactly 0.
- A part's sizes and colours: while its strength now is 0 they take the target's at once (a part switched on starts in
  its own colour); while its asked strength is 0 they stay (a part fading out only dims); otherwise they move by
  `share`. The key's colours, spread and round go by the larger of `key.strength` and `key.shadow`, and the
  atmosphere's colours by the larger of `bokeh` and `dust`, now and asked.
- The direction: while the light now is all off it takes the target's at once; while the light asked is all off it
  stays (a light fading out does not turn); otherwise it turns by `share` of the shorter arc.
- The seed is never eased: it stays while the atmosphere fades out (asked `bokeh` and `dust` both 0 while either is
  above 0 now), so a fading layout only dims, and is otherwise taken at once.

Sizes, colours and the direction are eased before the strengths of the same step, from the strengths as they were.

`key.cel` goes as the key's other sizes do. `cast.strength` and `cast.hair` are strengths; `cast.reach` and
`cast.rise` go by `cast.strength`, `cast.hairReach` and `cast.hairColor` by `cast.hair`. Neither keeps a light on by
itself: a light with only `cast` is all off.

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
- `place`: the pixel's centre as a share of the canvas width and height, (u, v), y down;
- `slope`: how the frame's coverage, blurred over about `reach` = 0.022 × the canvas height (in pixels), changes
  across the pixel: (that coverage `reach` to the right − `reach` to the left, `reach` below − `reach` above);
- `surface`, where the package has a light atlas (§7) and the figure's surface (§5) is more than 0.02 opaque at the
  pixel: its `normal` (x, y; y down) and `height` there, each its premultiplied value over that alpha. Elsewhere in
  the figure (a layer's thin parts, a layer with a texture of its own) there is none; `ahead`, the 12 heights met
  toward the light, the i-th at `cast.reach` × the canvas height × i / 12 pixels; `aheadMost`, at each of those the
  most of it and of eight unblurred heights about it, with p = max(1, the canvas height / 1000) pixels: p both across
  and down each way, and 2.5 p straight each way (`ahead` itself where that casts nothing, or off skin, where it does
  not count); `hairAhead`, the heights at half of and all of `cast.hairReach` × the canvas height toward the
  light; and `hairAheadMost`, at each of those two the most of it and of the arm's heights among five unblurred ones:
  there, and 2 pixels both across and down each way (`hairAhead` itself where that is 0.72 or less, and casts
  nothing). An arm's is one where the surface is flat, as an arm is laid on it (§5): its red and green over its alpha
  each within 0.01 of 0.5, and the alpha over 0.5. (Drawn larger than its atlas has it, a sharpened lock of hair reads
  as high as an arm along its edge, but is rounded there.) A height read toward the light is the surface's
  premultiplied blue over its alpha, as filtered (§5), and 0 where that alpha is 0.02 or less;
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
2. Key, while `key.strength` or `key.shadow` > 0, with `unit(x) = clamp(x, −1, 1)`:
   `across = unit(((u − 0.5)·towardX + (v − 0.5)·towardY) × key.spread)`,
   `facing = unit(−(slope.x·towardX + slope.y·towardY) × 1.5)`, `t = unit(across + facing × key.round)`; then each
   channel `lit = straight × (1 + key.color × key.strength × max(t, 0) − (1 − key.shadowColor) × key.shadow ×
   max(−t, 0))`, and `straight = lit` where `lit < straight`, otherwise `max(straight, roll(lit))` with
   `roll(x) = x` up to 0.75 and `0.75 + 0.25·(1 − exp(−(x − 0.75) / 0.25))` above: the lit side rolls off toward 1
   rather than clipping, and never comes out darker than it was. Black line work stays black.

   With a `surface`, `t` is found from it instead. With `ramp(a, b, x)` GLSL's `smoothstep`:
   - `n = (normal.x, normal.y, sqrt(max(0, 1 − |normal|²)) + 0.05)`, `L = (towardX, towardY, 0.7)`,
     `form = unit((n·L / (|n|·|L|) − 0.7 / |L|) × 1.8)`,
     `clear = ramp(0.905, 0.915, height) × ramp(0.93, 0.96, about)`,
     `t = unit(across × 0.9 × (1 − clear) + form × key.round × 0.45)`: what stands clear of the figure (a modelled
     arm's hand, §5) is out of the light's fall across the canvas, and keeps the face's tone. `about` is the height
     about the pixel (§5): the edge of one layer over another can read as high, a pixel or two wide, and is no hand.
   - `skin = 1 − ramp(0.66, 0.72, height)`. For i = 1…12 with `f = i / 12`, and `h` and `most` the i-th of `ahead` and
     `aheadMost`:
     `shade = max(shade, ramp(0.03, 0.09, h − height − cast.rise × f) × (1 − 0.6·f) × (1 − skin × ramp(0.58, 0.64, most)))`;
     `cast = shade × cast.strength`. So on skin only what stands a little above it casts (a chin, a collar, a pendant),
     and hair does not, nor its soft edge, which reads as some height between hair and what it lies over: a face and
     all that is worn on the body stand below 0.58, hair and what is worn in it above 0.64. Garments, and the hair
     behind the head, are as low as skin or lower, and count as it here.
   - `hairAt(i) = ramp(0.72, 0.86, hairAhead[i]) × (1 − ramp(0.885, 0.9, hairAheadMost[i]))`: what stands above hair
     (a modelled arm, §5) is no hair, nor is its blurred edge, which goes down through hair's height.
     `hair = 0.5 × (hairAt(0) + hairAt(1)) × skin × cast.hair`.

   Then, surface or not: `band = ramp(0.18, 0.3, t) − ramp(0.18, 0.3, −t)`, `t += (0.8·band − t) × key.cel`, and
   `t += (min(t, −0.8) − t) × cast` (`cast` and `hair` are 0 without a surface); `lit` and `straight` as above; last,
   each channel `straight ×= 1 + (cast.hairColor − 1) × hair`.
3. Rim, while `rim.strength` > 0: `facing = 1 − toward`, `around = clamp(2·(1 − near), 0, 1)`,
   `rim = rim.strength × (facing + (around − facing) × rim.wrap)`; each channel
   `straight = 1 − (1 − straight) × (1 − rim.color × rim)`, a screen, so it never darkens.
4. `glow = glow.strength × far × (1 − a)`, `under = (1 − glow) × (1 − min(1, 2·wide))`: the atmosphere keeps its
   distance from the outline.
5. The result, premultiplied: rgb = `straight × a + (glow.color × glow + behind.rgb × under) × (1 − a)`,
   a = `a + (glow + behind.a × under) × (1 − a)`.

So where the figure is opaque and more than a rim's width from its outline, only the key and the grade change it. The rim reaches
a rim's width in from the outline; a translucent part with nothing behind it on the canvas counts as outline there.
The glow and the atmosphere lie only where the figure does not cover.

## 5. How the reference player draws it

`FigureLighting` (`src/light/lightPass.ts`), at the end of every drawn frame (`drawFrame`), the live figure's and
a shown pose's alike:

1. The frame is resolved out of the multisampled canvas into a texture of the canvas's size (`blitFramebuffer`), with
   up to seven mip levels (fewer for a canvas under 64 pixels), clamped at the edges (a figure cut off by the canvas has no rim along the cut), and mipmapped.
2. One full-canvas triangle draws §4 over the canvas, blending off. The blurred coverage is four taps half a texel
   apart at mip level `clamp(log2(pixels) − 1, 0, 6)`, for `pixels` the rim's width or the glow's radius in buffer
   pixels; `toward` is taken that many pixels toward the light. `wide` is one sample at the last level; each of
   `slope`'s four is one sample at the level for `reach`.
3. Blending is left on, premultiplied over, as the figure's own drawing expects.

While no light is asked for, or once one has eased out to all off, it compiles, allocates and sends nothing, so a
figure without a light is drawn to the byte as before. Its copy of the frame is let go when the light is off. A
shader that fails to link leaves the figure unlit; a copy that cannot be made leaves it unlit until the canvas's size
changes. Since nothing says so, `pnpm check-gl` (`scripts/check-gl.ts`, run by CI on Chromium's SwiftShader and Firefox's
Mesa) draws the test figure on a real WebGL2 in every preset and one light with every part, with a light atlas: it fails
on any shader that does not compile or program that does not link, on any light that leaves the frame as it was, and on
any of a modelled hand's skin kept on the surface (below) at its sleeve's height. The unit tests' stand-in
WebGL compiles nothing.

Measured on an Apple M4 (Chrome, canvas 1073×1430): about 0.03 ms of CPU a frame for a rim and glow, 0.09 ms with the
atmosphere. GPU time a frame, more than with no light: about 1 ms for a rim and glow, about 2 ms with the key light
too, about 2.3 ms with the atmosphere's 30 spots (timer queries and synchronised frames, noisy).

With a light atlas and a key light, the figure is first drawn once more, before its colours, exactly as ever but
from the light atlas in place of the atlas, with no layer tint and without layers that carry a texture of their own;
that frame is kept (resolved, four mip levels) as the figure's surface, and the light pass reads it: `surface` at the
pixel unfiltered, `ahead` at mip level `(0.5 + 2.5·f) × (1 − skin)`, `hairAhead` at level 2.5, `about` at level 3. Its normals are as the
layers lie at rest: a layer's turning does not turn them.

A modelled arm is not in the light atlas. As it is laid over the figure it is laid on the kept surface too, by its
own coverage: flat (normal 128, 128) at height 0.9, and where its bare hand and wrist are at 1 (held as drawn, the
drawn hand laid where the modelled one is not is hand too). Both are in front
of all the rest (a light atlas's heights end at 0.88), so nothing casts a shadow on the arm but its own hand, and
what lies behind a raised hand (hair, the body's edge) does not show through in its shading; the hand, by its
height, is lit as the face is wherever it is held (§4), the sleeve as the body beside it. What
the portrait draws in front of the arm (hair over a shoulder) is drawn onto the surface again over it, from the
light atlas. The surface's mip levels are made after that, before the light pass reads them. An arm casts no hair's
shadow (§4); a lock of hair casts none either within some 2 pixels of one. Cloth drawn with a texture
of its own over an arm is not on the surface: past the arm it has the surface of what lies behind it. An arm fading
in or out over the empty canvas has its full height from the first: its shadow on hair does not fade
with it.

Measured as above in synchronised frames (drawn, then waited for): 6.7 ms with no light, 9.5 ms with a rim and glow,
10.1 ms with the key light too, 10.3 ms with a light atlas, cast shadows and the hair's shadow as well.

## 6. Ports

A port resolves, eases and lays out exactly as above (the conformance cases to within 1e−6) and draws §4 in its own
shader (to within 1/255 of the cases' `lit`). How it blurs coverage is its own, so long as the blur reaches about the
rim's width, the glow's radius and the key's `reach`. On a display that adds light to the room, where black is clear, a port may leave
the glow and the atmosphere out; the key, the rim and the grade still apply.

The Rust and Swift ports make each mip level of the frame's copy and of the surface as one bilinear sample of the
level above at the texel's centre, kept in the frame's format (8 bits a channel here): a 2×2 mean where the level above
is even; where it is odd, two neighbouring texels mixed unequally by where the centre falls, so some of its rows or
columns go unread and a line a texel wide may not reach the next level. That is what the reference player's `generateMipmap` gave where it was measured (Chrome,
ANGLE on Metal: level 6 of a 628 × 837 frame to within 1 of 255). Each port's light pass over that same frame then comes
to within 1.1/255 of the reference player's at every pixel, and the two ports to within 0.7/255 of each other.
How `generateMipmap` filters a level of odd size is the browser's and the GPU's own, outside this player's control;
where a browser filters otherwise, the terms read from the levels (`slope`, `toward`, `near`, `far`, `wide`, `ahead`)
may differ from these by up to what its levels differ.

## 7. The light atlas (`makeFigureLightAtlas`)

A package may carry a light atlas beside its atlas: an image of the same size and layout, RGBA, not premultiplied.
Red and green hold the surface normal's x and y at the texel (128 is none; x right, y down, as the layer lies at
rest), blue its height (0 the back, 255 the front), alpha the layer's own alpha where it is solid and 0 elsewhere. A
host hands it to the player (`loadLightAtlas`, `setLightAtlas`); a package swapped in starts without one. Without one
the light is as §4 has it without a `surface`. The player premultiplies an `HTMLImageElement` as it uploads it, but
WebGL takes an `ImageBitmap`'s pixels as they were made: one handed to `setLightAtlas` is made premultiplied
(`createImageBitmap(…, { premultiplyAlpha: 'premultiply' })`), or the surface's soft edges read too high.

`makeFigureLightAtlas(pixels, width, height, layers)` makes it from the atlas's own texels and each layer's
rectangle, role and `depth`, with no other input, so every tool makes the same one:

- A layer whose role begins `mouth`, `nose`, `eye`, `iri`, `maniac`, `lovestruck`, `anger`, `speechless` or `accent`
  is left clear: the light sees the surface behind a feature or an effect.
- A texel is solid where its alpha is at least 128. What a layer paints more thinly (a shadow it lays on the skin
  under it, a glow) has no surface.
- The solid alpha (alpha / 255 where solid, else 0), with 48 texels of clear margin, is box-blurred twice at each of
  the radii 3, 9 and 22 texels, weights 0.25, 0.35, 0.4 (a face: 24 and 44, weights 0.4 and 0.6). `rounding` is the
  weighted sum of the blurs; the slope is the weighted sum of `radius × (blur one texel on − one texel back)`, each
  way.
- `normal.xy = −slope × 0.9` (a face: × 0.25), its length held to 0.92;
  `height = min(1, clamp((depth − 0.5) / 0.8, 0, 1) × 0.85 + 0.03 × rounding)`. The rounding stays under what casts a
  shadow, so a layer never shades itself; front hair (depth 1.28) lands in the hair's heights, a face (1) in skin's.
- Each channel is written as `floor(value × 255 + d)`, normals as `normal × 0.5 + 0.5`, so eight bits band less.
  `d` is in 0…1, from the texel's index `i = y × width + x` in the whole atlas and the channel `c` (0, 1, 2), in
  32-bit integer arithmetic: `h = imul(4i + c + 1, 0x9E3779B1)`, `h ^= h >>> 15`, `h = imul(h, 0x85EBCA6B)`,
  `h ^= h >>> 13`, `d = (h as unsigned) / 2³²`.
- A layer's rectangle in texels is its `atlas` x, y, w and h, each times the atlas's width or height and rounded to
  the nearest integer on its own, kept inside the atlas; a layer under 2 texels either way is skipped. A `depth` that
  is absent counts as 1. Layers are written in order, a later one over an earlier where rectangles overlap. Blurs
  are kept in 32-bit floats; the normal's length is `sqrt(x² + y²)`.

