// Her layers, drawn as the Mac's Metal player draws them (RigPreviewRenderer, RigMetalShaders):
// premultiplied colour in gamma space, the body's roll and breath in the vertex stage, and each
// iris clipped by its own eye white through a mask drawn first; over them all, the thinking
// sticker by her head.
//
// `rows` is 1 drawn the right way up, −1 drawn into her four-sample canvas upside down, its rows up
// from the bottom as ANGLE lays the web's GL framebuffers in Metal's memory (`render::SAMPLES`): set
// by each pipeline with its samples. The eye mask, drawn the right way up, is then read with its rows
// turned.

// A crying eye's tears are read in a branch on the layer, at the level their own stretched place asks for, as the web's
// `texture` reads them. A triangle is of one layer, so the pixels beside one another take that branch together.
diagnostic(off, derivative_uniformity);

override rows: f32 = 1.0;

struct Frame {
    // (width, height, her lower edge in target pixels, a bust's fade height in target pixels)
    canvas: vec4<f32>,
    // (pivot.x, pivot.y, bend height, angle)
    bend: vec4<f32>,
    // (center x, upper y, lower y, amount)
    lift: vec4<f32>,
    // The thinking sticker: (center x, center y, half side, amount); its ink (r, g, b, phase).
    sticker: vec4<f32>,
    ink: vec4<f32>,
    // Her crying eyes: (seconds, eyeCry, left layer, right layer; -1 for none), and each one's
    // place in the atlas (x, y, w, h).
    cry: vec4<f32>,
    cry_left: vec4<f32>,
    cry_right: vec4<f32>,
    // Her scalp redrawn over her face (`RigCrownOcclusion`): opaque above the band's start and
    // gone below its end, in the back hair's own height (start, end), and the back hair's place
    // in the atlas (y, h); then how opaque her face and the back hair are now.
    crown: vec4<f32>,
    // Then, in `z`, how far she is lifted for glasses that add light to the room (`glowed`); in `w`,
    // how much of her brows is drawn again over her front hair (`browOverHair`).
    crown_opacity: vec4<f32>,
    // Her upper body's pitch (`RigBodyLift.pitchCoefficients`): (shoulder y, scale − 1, shift, 0).
    pitch: vec4<f32>,
    // Her neck drawn over her open top (`RigNeckSurface`): in its own height, the band it fades
    // out through and across its drawing the contour's span (start, end, left, right); its place
    // in the atlas (x, y, w, h); its layer (−1 for none); the contour's 16 columns' (start, end).
    neck: vec4<f32>,
    neck_atlas: vec4<f32>,
    neck_layer: vec4<f32>,
    neck_bands: array<vec4<f32>, 8>,
    // How the atlas is read (`atlasSampling.ts`), by how large an atlas pixel is drawn: (0 as it
    // always was, 1 Catmull-Rom from level 0, 2 leaning to the finer level by a LOD bias; the bias;
    // and the finest level a layer packed finer than the rest is read at: `atlas_read`); then how opaque her face is, for
    // what is seen from behind it (`shade`).
    sampling: vec4<f32>,
    // How much of a layer a switch has moved part way is drawn at in each of its two places
    // (`switchedStack`), four to a vector: `held` below says which. Written only while one is.
    shares: array<vec4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
// Per layer: (opacity, iris side, mask side, mask weight); sides are 1 left, 2 right. A layer cut to others (`ClipMasks`)
// is drawn as an iris is, with the texture its mask is in in the eye mask's place, `iris side` the channel.
// Per layer, then (from 512) per layer seen from behind the face, as `Pose.behind` draws it again. `mask side` is 3 for
// such a layer in its own place, only past her face, and 4 where it is drawn again, only on it.
@group(0) @binding(1) var<uniform> layers: array<vec4<f32>, 1024>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
// Per layer: its colour multiple (r, g, b), as a turn key holds it; and 2 if it is packed finer than the rest of the
// atlas (`atlasLayerFiner`), else 1.
@group(0) @binding(4) var<uniform> tints: array<vec4<f32>, 512>;
// Reads the atlas as `atlas_sampler` does, but no finer than level 1 (`createFinerAtlasSampler`).
@group(0) @binding(5) var finer_sampler: sampler;
@group(1) @binding(0) var eye_mask: texture_2d<f32>;

// Catmull-Rom in 9 bilinear taps of `level` (`CATMULL_ROM_GLSL`, `CATMULL_ROM_LEVELS_GLSL`): the 16 texels of the 4×4 kernel,
// the middle pairs merged by where their weights put them; clamped back to premultiplied colour, as
// the kernel overshoots.
fn catmull_rom(t: texture_2d<f32>, s: sampler, uv: vec2<f32>, level: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(t, u32(level)));
    let sample_pos = uv * size;
    let tex_pos1 = floor(sample_pos - 0.5) + 0.5;
    let f = sample_pos - tex_pos1;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let offset12 = w2 / w12;
    let p0 = (tex_pos1 - 1.0) / size;
    let p3 = (tex_pos1 + 2.0) / size;
    let p12 = (tex_pos1 + offset12) / size;
    var r = vec4<f32>(0.0);
    r += textureSampleLevel(t, s, vec2<f32>(p0.x, p0.y), level) * w0.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p0.y), level) * w12.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p0.y), level) * w3.x * w0.y;
    r += textureSampleLevel(t, s, vec2<f32>(p0.x, p12.y), level) * w0.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p12.y), level) * w12.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p12.y), level) * w3.x * w12.y;
    r += textureSampleLevel(t, s, vec2<f32>(p0.x, p3.y), level) * w0.x * w3.y;
    r += textureSampleLevel(t, s, vec2<f32>(p12.x, p3.y), level) * w12.x * w3.y;
    r += textureSampleLevel(t, s, vec2<f32>(p3.x, p3.y), level) * w3.x * w3.y;
    let a = clamp(r.a, 0.0, 1.0);
    return vec4<f32>(clamp(r.rgb, vec3<f32>(0.0), vec3<f32>(a)), a);
}

// A read where the GPU chooses the level.
fn linear(t: texture_2d<f32>, s: sampler, uv: vec2<f32>) -> vec4<f32> {
    if (frame.sampling.x == 2.0) {
        return textureSampleBias(t, s, uv, frame.sampling.y);
    }
    return textureSample(t, s, uv);
}

// The atlas for `layer`, read as `frame.sampling` has it (`atlasSample`): a layer packed finer than the rest no finer than
// a level down until it is drawn large, and little by little at its own (`atlasFinerLevel`). Where the GPU chooses the
// level both reads are made: which layer a pixel is of is not uniform, and such a read has to be.
fn atlas_read(uv: vec2<f32>, layer: u32) -> vec4<f32> {
    let finer = tints[layer].w == 2.0;
    if (frame.sampling.x == 1.0) {
        let level = select(0.0, frame.sampling.z, finer);
        if (level <= 0.0 || level >= 1.0) {
            return catmull_rom(atlas, atlas_sampler, uv, level);
        }
        return mix(catmull_rom(atlas, atlas_sampler, uv, 0.0), catmull_rom(atlas, atlas_sampler, uv, 1.0), level);
    }
    let as_it_is = linear(atlas, atlas_sampler, uv);
    if (frame.sampling.z == 0.0) {
        return as_it_is;
    }
    return select(as_it_is, linear(atlas, finer_sampler, uv), finer);
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    /// Its slot in `layers`: the layer's own, or 512 on for its copy behind the face; 1024 on, none:
    /// her face's silhouette and her scalp over it, as opaque as `frame.crown_opacity` has them;
    /// 1536 on, a brow drawn again over her hair, kept to her face's coverage (the mask's alpha).
    /// And 2048 · `held` more, drawn at the `held`th of `frame.shares` (from 1; 0, whole).
    @location(2) @interpolate(flat) state: u32,
};

fn bent(p: vec2<f32>) -> vec2<f32> {
    let b = frame.bend;
    let offset = p - b.xy;
    var share = 1.0;
    if (b.z > 0.0) {
        share = smoothstep(0.0, 1.0, -offset.y / b.z);
    }
    let angle = b.w * share;
    let c = cos(angle);
    let s = sin(angle);
    return b.xy + vec2<f32>(offset.x * c - offset.y * s, offset.x * s + offset.y * c);
}

// Her upper body leans, turning in perspective, then rises (`RigBodyLift.project`).
fn lifted(point: vec2<f32>) -> vec2<f32> {
    let f = frame.lift;
    let q = frame.pitch;
    var p = point;
    if (q.y != 0.0 || q.z != 0.0) {
        let span = max(1.0, f.z - q.x);
        let t = clamp((f.z - p.y) / span, 0.0, 1.0);
        let share = t * t * (3.0 - 2.0 * t);
        p.x = f.x + (p.x - f.x) * (1.0 + q.y * share);
        p.y += q.z * share + select(q.y * span * t * t * (1.0 - t), (p.y - q.x) * q.y, p.y < q.x);
    }
    let span = max(1.0, f.z - f.y);
    let t = clamp((f.z - p.y) / span, 0.0, 1.0);
    let amount = clamp(f.w, -span * 0.08, span * 0.08);
    let gradient = amount * 6.0 * t * (1.0 - t) / span;
    let away = clamp((abs(p.x - f.x) / span - 0.5) / 0.5, 0.0, 1.0);
    let widened = (1.0 / sqrt(1.0 + gradient) - 1.0) * (1.0 - away * away * (3.0 - 2.0 * away));
    return vec2<f32>(f.x + (p.x - f.x) * (1.0 + widened), p.y - amount * t * t * (3.0 - 2.0 * t));
}

// Where a point of her canvas goes in clip space (`gl_Position` in the web's vertex stages), by the arithmetic the web's
// is compiled to on Metal: 2 / c, then one fused multiply and add. Written `(1.0 - p.y / c.y * 2.0) * rows`, it is not
// fused where her canvas is drawn upside down (`rows` −1): wgpu compiles its Metal modules to keep positions as written.
// Some vertices then land a last place up or down from the web's.
fn on_canvas(p: vec2<f32>) -> vec4<f32> {
    let per = 2.0 * (1.0 / frame.canvas.xy);
    return vec4<f32>(fma(p.x, per.x, -1.0), fma(-p.y, per.y, 1.0) * rows, 0.0, 1.0);
}

@vertex
fn vs(@location(0) position: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) layer: u32, @builtin(instance_index) behind: u32) -> Out {
    let p = lifted(bent(position));
    var out: Out;
    out.position = on_canvas(p);
    out.uv = uv;
    out.layer = layer;
    out.state = layer + 512u * behind;
    return out;
}

@fragment
fn mask_fs(in: Out) -> @location(0) vec4<f32> {
    let alpha = atlas_read(in.uv, in.layer).a;
    if (in.state >= 1536u) {
        // Her face's coverage, for brows shown through her hair.
        return vec4<f32>(0.0, 0.0, 0.0, alpha);
    }
    if (in.state >= 1024u) {
        // Her face's silhouette, cut where it is less than a quarter opaque.
        return vec4<f32>(0.0, 0.0, step(0.25, alpha * frame.crown_opacity.x), 0.0);
    }
    let l = layers[in.layer];
    let a = alpha * l.w;
    return vec4<f32>(select(0.0, a, l.z == 1.0), select(0.0, a, l.z == 2.0), 0.0, 0.0);
}

// Whether a crying eye's pixel is water (`tear_water_mask`): bluish, or a pale highlight, below
// the eye.
fn water(color: vec4<f32>, y: f32) -> f32 {
    let straight = color.rgb / max(color.a, 0.001);
    let blue = smoothstep(0.06, 0.18, straight.b - straight.r) * smoothstep(0.04, 0.16, straight.g - straight.r);
    let pale = smoothstep(0.72, 0.94, max(straight.r, straight.g)) * smoothstep(-0.02, 0.08, straight.b - straight.r);
    return max(blue, pale) * smoothstep(0.25, 0.33, y) * smoothstep(0.01, 0.12, color.a);
}

// Where the drawn tear runs across its layer at height `y` (`tear_center`), on the left or right.
fn tear_center(y: f32, side: f32) -> f32 {
    if (side < 0.0) {
        if (y < 0.39) { return mix(0.23, 0.27, clamp((y - 0.29) / 0.10, 0.0, 1.0)); }
        if (y < 0.52) { return mix(0.27, 0.24, (y - 0.39) / 0.13); }
        if (y < 0.70) { return mix(0.24, 0.30, (y - 0.52) / 0.18); }
        if (y < 0.89) { return mix(0.30, 0.27, (y - 0.70) / 0.19); }
        return 0.27;
    }
    if (y < 0.40) { return mix(0.77, 0.73, clamp((y - 0.30) / 0.10, 0.0, 1.0)); }
    if (y < 0.53) { return mix(0.73, 0.76, (y - 0.40) / 0.13); }
    if (y < 0.71) { return mix(0.76, 0.70, (y - 0.53) / 0.18); }
    if (y < 0.90) { return mix(0.70, 0.73, (y - 0.71) / 0.19); }
    return 0.73;
}

// A crying eye's tears (`sceneFragment`'s cry): the drawn tear stretches down and draws back on
// a cycle, and a drop falls from its foot. `color` is the layer's own pixel at `local`.
fn crying(color: vec4<f32>, local: vec2<f32>, rect: vec4<f32>, side: f32, layer: u32) -> vec4<f32> {
    let root_y = select(0.30, 0.29, side < 0.0);
    let span = 0.70;
    let cycle = fract(frame.cry.x * 0.62 + select(0.055, 0.0, side < 0.0));
    let grow = smoothstep(0.02, 0.29, cycle) * (1.0 - smoothstep(0.34, 0.52, cycle));
    let recoil = smoothstep(0.34, 0.58, cycle) * (1.0 - smoothstep(0.78, 0.98, cycle));
    let stretch = 0.775 + grow * 0.075 - recoil * 0.035;
    let source_y = root_y + (local.y - root_y) / stretch;
    let progress = clamp((local.y - root_y) / (span * stretch), 0.0, 1.0);
    let tip = smoothstep(0.62, 0.98, progress);
    let widen = 1.0 + tip * (0.07 + grow * 0.13);
    let center = tear_center(source_y, side);
    let source = vec2<f32>(center + (local.x - center) / widen, source_y);
    let attached = atlas_read(rect.xy + source * rect.zw, layer);
    let base = water(color, local.y);
    let attached_water = water(attached, source_y) * step(root_y, local.y) * step(local.y, root_y + span * stretch);

    let drop = clamp((cycle - 0.27) / 0.62, 0.0, 1.0);
    let visible = smoothstep(0.25, 0.34, cycle) * (1.0 - smoothstep(0.84, 0.98, cycle));
    let drop_y = select(0.90, 0.89, side < 0.0);
    let drop_x = tear_center(drop_y, side);
    let at = vec2<f32>(drop_x + side * drop * 0.012 + sin(drop * 3.14159265) * side * 0.004, 0.83 + drop * 0.10 + drop * drop * 0.035);
    let radius = vec2<f32>(mix(0.042, 0.031, drop), mix(0.052, 0.039, drop));
    let drop_source = vec2<f32>(drop_x + (local.x - at.x) * (0.068 / radius.x), drop_y + (local.y - at.y) * (0.072 / radius.y));
    let drop_sample = atlas_read(rect.xy + drop_source * rect.zw, layer);
    let drop_water = water(drop_sample, drop_source.y) * step(0.805, drop_source.y) * step(drop_source.y, 0.955) * visible;

    let dry = color * (1.0 - base);
    let tear = attached * attached_water;
    let moving = tear + drop_sample * drop_water * (1.0 - tear.a);
    return dry + moving * (1.0 - dry.a);
}

// One column of the neck's contour: (start, end).
fn neck_band(i: i32) -> vec2<f32> {
    let pair = frame.neck_bands[i / 2];
    return select(pair.xy, pair.zw, i % 2 == 1);
}

// How much of her neck shows at `uv`, fading down its contour into her top's skin.
fn neck_opacity(uv: vec2<f32>) -> f32 {
    let local = (uv - frame.neck_atlas.xy) / frame.neck_atlas.zw;
    var band = frame.neck.xy;
    if (frame.neck.w > frame.neck.z) {
        let column = clamp((local.x - frame.neck.z) / (frame.neck.w - frame.neck.z), 0.0, 1.0) * 15.0;
        let left = min(i32(floor(column)), 14);
        band = mix(neck_band(left), neck_band(left + 1), column - f32(left));
    }
    return 1.0 - smoothstep(band.x, band.y, local.y);
}

@fragment
fn color_fs(in: Out) -> @location(0) vec4<f32> {
    return shade(in, atlas_read(in.uv, in.layer));
}

// A layer with a picture of its own instead of its place in the atlas (`u_own_uv`): the body a
// modelled gesture arm leaves bare, drawn in its host's place.
@group(2) @binding(0) var own: texture_2d<f32>;
@group(2) @binding(1) var own_sampler: sampler;
// The layer's place in the atlas, where its picture lies in its own (offset, scale), and 1 if that is finer than the
// rest of the atlas and has levels (`texelsFiner`), else 0.
struct Own {
    rect: vec4<f32>,
    uv: vec4<f32>,
    finer: vec4<f32>,
};
@group(2) @binding(2) var<uniform> own_at: Own;

// A picture of its own, read as `frame.sampling` has it (`atlasSample`): a finer one as such a layer of the atlas is.
fn own_read(uv: vec2<f32>) -> vec4<f32> {
    let level = own_at.finer.x * frame.sampling.z;
    if (frame.sampling.x == 1.0) {
        if (level <= 0.0 || level >= 1.0) {
            return catmull_rom(own, own_sampler, uv, level);
        }
        return mix(catmull_rom(own, own_sampler, uv, 0.0), catmull_rom(own, own_sampler, uv, 1.0), level);
    }
    if (level >= 1.0) {
        return linear(own, finer_sampler, uv);
    }
    return linear(own, own_sampler, uv);
}

fn own_sample(in: Out) -> vec4<f32> {
    return own_read(own_at.uv.xy + (in.uv - own_at.rect.xy) / own_at.rect.zw * own_at.uv.zw);
}

@fragment
fn own_fs(in: Out) -> @location(0) vec4<f32> {
    return shade(in, own_sample(in));
}

// A glint on a piece of her jewellery (`accessoryGlint.ts`): the star, its own picture, read
// across the square from its piece's place in the atlas; as bright and coloured as `own_at.uv`
// has it (the light's colour times how bright, how bright), then shaded as its piece.
@fragment
fn glint_fs(in: Out) -> @location(0) vec4<f32> {
    return shade(in, own_read((in.uv - own_at.rect.xy) / own_at.rect.zw) * own_at.uv);
}

// Only where it is drawn (`CLOTH_DRAWN`): a cloth marking the stencil, its colour left alone.
@fragment
fn own_mark_fs(in: Out) -> @location(0) vec4<f32> {
    let color = own_sample(in);
    if (color.a < 4.0 / 255.0) {
        discard;
    }
    return color;
}

// The same, of a layer as the atlas has it.
@fragment
fn mark_fs(in: Out) -> @location(0) vec4<f32> {
    let color = shade(in, atlas_read(in.uv, in.layer));
    if (color.a < 4.0 / 255.0) {
        discard;
    }
    return color;
}

// The layer's pixel with a crying eye's tears run, if it is one.
fn wept(in: Out, sampled: vec4<f32>) -> vec4<f32> {
    let layer = f32(in.layer);
    if (frame.cry.y > 0.001 && (layer == frame.cry.z || layer == frame.cry.w)) {
        let left = layer == frame.cry.z;
        let rect = select(frame.cry_right, frame.cry_left, left);
        return crying(sampled, (in.uv - rect.xy) / rect.zw, rect, select(1.0, -1.0, left), in.layer);
    }
    return sampled;
}

// What a layer is cut to (`ClipMasks`): how much of the pixel its drawing covers, however faint it is now, into the
// red channel, or the green of a copy (512 on).
fn covering(in: Out, alpha: f32) -> vec4<f32> {
    return select(vec4<f32>(alpha, 0.0, 0.0, 0.0), vec4<f32>(0.0, alpha, 0.0, 0.0), in.state >= 512u);
}

@fragment
fn clip_fs(in: Out) -> @location(0) vec4<f32> {
    return covering(in, wept(in, atlas_read(in.uv, in.layer)).a);
}

@fragment
fn own_clip_fs(in: Out) -> @location(0) vec4<f32> {
    return covering(in, wept(in, own_sample(in)).a);
}

fn shade(in: Out, sampled: vec4<f32>) -> vec4<f32> {
    let slot = in.state % 2048u;
    let held = in.state / 2048u;
    let over_hair = slot >= 1536u;
    let crowned = slot >= 1024u && !over_hair;
    var l = layers[select(slot, in.layer, slot >= 1024u)];
    if (crowned) {
        // (Her hair's own side: that of what it is cut to, if it is.)
        l = vec4<f32>(frame.crown_opacity.y, l.y, 0.0, 0.0);
    }
    if (over_hair) {
        // (Kept to her face, not to what the brow may be cut to in its own place.)
        l = vec4<f32>(l.x * frame.crown_opacity.w, 0.0, 0.0, 0.0);
    }
    if (held > 0u) {
        l.x *= frame.shares[(held - 1u) / 4u][(held - 1u) % 4u];
    }
    let color = wept(in, sampled);
    let layer = f32(in.layer);
    var masked = vec2<i32>(in.position.xy);
    if (rows < 0.0) {
        masked.y = i32(textureDimensions(eye_mask).y) - 1 - masked.y;
    }
    let eye = textureLoad(eye_mask, masked, 0);
    var clip = 1.0;
    if (l.y == 1.0) {
        clip = eye.r;
    } else if (l.y == 2.0) {
        clip = eye.g;
    }
    if (crowned) {
        let v = (in.uv.y - frame.crown.z) / frame.crown.w;
        var crown = 1.0;
        if (frame.crown.y > frame.crown.x) {
            crown = 1.0 - smoothstep(frame.crown.x, frame.crown.y, v);
        }
        clip *= eye.b * crown;
    }
    if (over_hair) {
        clip *= eye.a;
    }
    if (l.z >= 3.0) {
        // Where her face is painted by a sixteenth it is what hides (`FACE_PAINTED`).
        let on_face = eye.a * frame.sampling.w >= 0.0625;
        if (on_face != (l.z == 4.0)) {
            discard;
        }
    }
    var fade = 1.0;
    if (!crowned && layer == frame.neck_layer.x && frame.neck.y > frame.neck.x) {
        fade *= neck_opacity(in.uv);
    }
    return glowed(vec4<f32>(color.rgb * tints[in.layer].rgb, color.a) * l.x * clip * fade, frame.crown_opacity.z);
}

// A bust's soft lower edge (`bustFade.ts`): over the finished figure, light and all, what is drawn
// times how much of it shows there, so layers over layers fade as one.
@vertex
fn bust_fade_vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(select(-1.0, 3.0, index == 1u), select(-1.0, 3.0, index == 2u), 0.0, 1.0);
}

// Her canvas as resolved, upside down, written the right way up (over `bust_fade_vs`'s triangle,
// every pixel).
@group(0) @binding(0) var resolved: texture_2d<f32>;

@fragment
fn turn_back_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(resolved, vec2<i32>(i32(at.x), i32(textureDimensions(resolved).y) - 1 - i32(at.y)), 0);
}

@fragment
fn bust_fade_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    // Below her lower edge (a target wider than her proportions leaves room there) is not hers.
    let shown = smoothstep(0.0, 1.0, (frame.canvas.z - at.y) / frame.canvas.w);
    if (shown >= 1.0 || at.y > frame.canvas.z) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, shown);
}

// The thinking sticker (`stickerVertex`, `stickerFragment`): a ring of her line colour around
// paper, its inner band filling in as it turns, carried with her body's roll and breath.
@vertex
fn sticker_vs(@builtin(vertex_index) index: u32) -> Out {
    var corners = array<vec2<f32>, 6>(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
    let corner = corners[index];
    let p = frame.sticker.xy + corner * frame.sticker.z;
    var out: Out;
    out.position = on_canvas(p);
    out.uv = corner;
    out.layer = 0u;
    out.state = 0u;
    return out;
}

@fragment
fn sticker_fs(in: Out) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    let aa = max(fwidth(r), 0.01);
    let ring = (1.0 - smoothstep(0.90 - aa, 0.90 + aa, r)) * smoothstep(0.39 - aa, 0.39 + aa, r);
    let paper = (1.0 - smoothstep(0.86 - aa, 0.86 + aa, r)) * smoothstep(0.43 - aa, 0.43 + aa, r);
    let inner = (1.0 - smoothstep(0.76 - aa, 0.76 + aa, r)) * smoothstep(0.53 - aa, 0.53 + aa, r);
    let sweep = fract((atan2(in.uv.y, in.uv.x) - frame.ink.w) / 6.2831853);
    let a = ring * frame.sticker.w;
    var tint = mix(frame.ink.rgb, vec3<f32>(1.0), paper);
    tint = mix(tint, frame.ink.rgb, inner * (0.2 + 0.8 * sweep));
    return glowed(vec4<f32>(tint * a, a), frame.crown_opacity.z);
}

// On glasses that add light to the room, black is clear and what is dark is faint: her lines and
// dark hair were gone, the room's edges seen through her. Lifted by `amount` (0 none, 1 the most),
// her darkest is no longer black (0.3 of the way to white at the most) and her darks open up, her
// middle tones hardly and her lights not at all: lifting them too washed a pale portrait out to
// white on the glasses' emulator.
// Premultiplied in and out.
fn glowed(c: vec4<f32>, amount: f32) -> vec4<f32> {
    if (amount <= 0.0 || c.a <= 0.0) {
        return c;
    }
    let straight = clamp(c.rgb / c.a, vec3<f32>(0.0), vec3<f32>(1.0));
    let lift = 1.0 - straight;
    let lifted = straight + 0.3 * amount * lift * lift * lift;
    return vec4<f32>(lifted * c.a, c.a);
}
