// Her light over a frame already drawn (docs/light.md §4–5, lightPass.ts): `lit` is figureLightPixel
// (light.rs `pixel`), `light_fs` gathers what it reads from the frame's copy and her surface. The
// canvas here is y down, as the frame and her light atlas are: no flips.

struct LightUniforms {
    // Buffer pixels: width, height.
    size: vec4<f32>,
    // Toward the light, y down.
    toward: vec4<f32>,
    // Strength, shadow, spread, round.
    key: vec4<f32>,
    key_color: vec4<f32>,
    key_shadow_color: vec4<f32>,
    // The key's reach in pixels, and its mip level.
    key_reach: vec4<f32>,
    // Whether there is a surface to read (then the cast shadows' strength, kept above 0), their reach in
    // pixels and rise, the light's height.
    shadow: vec4<f32>,
    // How much the form counts, how much it falls into bands (cel), how much of across stays.
    style: vec4<f32>,
    // The hair's shadow, and how far it is moved in pixels.
    hair: vec4<f32>,
    hair_color: vec4<f32>,
    // Strength, width in pixels, wrap, mip level.
    rim: vec4<f32>,
    rim_color: vec4<f32>,
    // Strength, radius in pixels, mip level.
    glow: vec4<f32>,
    glow_color: vec4<f32>,
    // Colour, amount.
    grade: vec4<f32>,
    // Bokeh, dust.
    atmosphere: vec4<f32>,
    atmosphere_color: vec4<f32>,
    atmosphere_accent: vec4<f32>,
    // Centre and radius in buffer pixels (y down), and brightness; the hues four to a vec4.
    bokeh: array<vec4<f32>, 6>,
    bokeh_hue: array<vec4<f32>, 2>,
    dust: array<vec4<f32>, 24>,
    dust_hue: array<vec4<f32>, 6>,
}

@group(0) @binding(0) var<uniform> u: LightUniforms;
@group(0) @binding(1) var frame_copy: texture_2d<f32>;
@group(0) @binding(2) var surface: texture_2d<f32>;
@group(0) @binding(3) var filtered: sampler;

// Her surface at the pixel, and the heights read about it.
struct Ground {
    normal: vec2<f32>,
    height: f32,
    ahead: array<f32, 12>,
    // The most of each of those and of the eight heights about it.
    ahead_most: array<f32, 12>,
    hair_ahead: vec2<f32>,
    // The most of each of those and of the five heights about it.
    hair_ahead_most: vec2<f32>,
    about: f32,
}

// What one pixel's lighting reads (FigureLightSample).
struct Read {
    figure: vec4<f32>,
    place: vec2<f32>,
    slope: vec2<f32>,
    has_surface: bool,
    ground: Ground,
    toward: f32,
    near: f32,
    far: f32,
    wide: f32,
    behind: vec4<f32>,
}

const LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);

fn hair_at(height: f32, most: f32) -> f32 {
    // Up to hair's height and no further: what stands above it (a modelled arm) is no hair, nor is its blurred edge.
    return smoothstep(0.72, 0.86, height) * (1.0 - smoothstep(0.885, 0.9, most));
}

// figureLightPixel.
fn lit(r: Read) -> vec4<f32> {
    let figure = r.figure;
    var straight = select(vec3<f32>(0.0), figure.rgb / figure.a, figure.a > 0.0);
    if (u.grade.w > 0.0) {
        let before = dot(straight, LUMA);
        var tinted = straight * u.grade.rgb;
        let after = dot(tinted, LUMA);
        tinted = min(vec3<f32>(1.0), tinted * select(1.0, before / after, after > 1e-4));
        straight += (tinted - straight) * u.grade.w;
    }
    if (u.key.x > 0.0 || u.key.y > 0.0) {
        let toward = u.toward.xy;
        let across = clamp(dot(r.place - 0.5, toward) * u.key.z, -1.0, 1.0);
        let facing = clamp(-dot(r.slope, toward) * 1.5, -1.0, 1.0);
        var t = clamp(across + facing * u.key.w, -1.0, 1.0);
        var cast_shade = 0.0;
        var hair_shade = 0.0;
        if (r.has_surface) {
            let g = r.ground;
            let n = normalize(vec3<f32>(g.normal, sqrt(max(0.0, 1.0 - dot(g.normal, g.normal))) + 0.05));
            let l = normalize(vec3<f32>(toward, u.shadow.w));
            let form = clamp((dot(n, l) - l.z) * 1.8, -1.0, 1.0);
            let skin = 1.0 - smoothstep(0.66, 0.72, g.height);
            var shade = 0.0;
            for (var i = 1; i <= 12; i++) {
                let f = f32(i) / 12.0;
                let hq = g.ahead[i - 1];
                shade = max(shade, smoothstep(0.03, 0.09, hq - g.height - u.shadow.z * f) * (1.0 - 0.6 * f) * (1.0 - skin * smoothstep(0.58, 0.64, g.ahead_most[i - 1])));
            }
            if (u.hair.x > 0.0) {
                hair_shade = 0.5 * (hair_at(g.hair_ahead.x, g.hair_ahead_most.x) + hair_at(g.hair_ahead.y, g.hair_ahead_most.y)) * skin * u.hair.x;
            }
            let clear = smoothstep(0.905, 0.915, g.height) * smoothstep(0.93, 0.96, g.about);
            t = clamp(across * u.style.z * (1.0 - clear) + form * u.key.w * u.style.x, -1.0, 1.0);
            cast_shade = shade * u.shadow.x;
        }
        let band = smoothstep(0.18, 0.3, t) - smoothstep(0.18, 0.3, -t);
        t = mix(t, band * 0.8, u.style.y);
        t = mix(t, min(t, -0.8), cast_shade);
        let lit = straight * (1.0 + u.key_color.rgb * u.key.x * max(t, 0.0) - (1.0 - u.key_shadow_color.rgb) * u.key.y * max(-t, 0.0));
        let rolled = mix(lit, 0.75 + 0.25 * (1.0 - exp(-(lit - 0.75) / 0.25)), step(vec3<f32>(0.75), lit));
        straight = mix(lit, max(straight, rolled), step(straight, lit));
        straight *= mix(vec3<f32>(1.0), u.hair_color.rgb, hair_shade);
    }
    if (u.rim.x > 0.0) {
        let facing = 1.0 - r.toward;
        let around = clamp(2.0 * (1.0 - r.near), 0.0, 1.0);
        let rim = u.rim.x * (facing + (around - facing) * u.rim.z);
        straight = 1.0 - (1.0 - straight) * (1.0 - u.rim_color.rgb * rim);
    }
    let glow = u.glow.x * r.far * (1.0 - figure.a);
    // The atmosphere keeps its distance from the outline.
    let under = (1.0 - glow) * (1.0 - min(1.0, 2.0 * r.wide));
    let around = u.glow_color.rgb * glow + r.behind.rgb * under;
    return vec4<f32>(straight * figure.a + around * (1.0 - figure.a), figure.a + (glow + r.behind.a * under) * (1.0 - figure.a));
}

fn over(back: vec4<f32>, hue: f32, a: f32) -> vec4<f32> {
    let c = mix(u.atmosphere_color.rgb, u.atmosphere_accent.rgb, hue);
    return vec4<f32>(c * a + back.rgb * (1.0 - a), a + back.a * (1.0 - a));
}

// figureAtmosphereBehind, at a point in buffer pixels.
fn behind(p: vec2<f32>) -> vec4<f32> {
    var back = vec4<f32>(0.0);
    if (u.atmosphere.x > 0.0) {
        for (var i = 0; i < 6; i++) {
            let s = u.bokeh[i];
            let d = length(p - s.xy) / s.z;
            back = over(back, u.bokeh_hue[i / 4][i % 4], s.w * u.atmosphere.x * 0.7 * (1.0 - smoothstep(0.35, 1.0, d)) * (0.85 + 0.15 * smoothstep(0.55, 0.95, d)));
        }
    }
    if (u.atmosphere.y > 0.0) {
        for (var i = 0; i < 24; i++) {
            let s = u.dust[i];
            back = over(back, u.dust_hue[i / 4][i % 4], s.w * u.atmosphere.y * (1.0 - smoothstep(0.0, 1.0, length(p - s.xy) / s.z)));
        }
    }
    return back;
}

// Coverage blurred over about a texel of mip level `lod`: four taps of it, half a texel out each way.
fn coverage(at: vec2<f32>, lod: f32) -> f32 {
    let d = exp2(lod) * 0.5 / u.size.xy;
    return 0.25 * (textureSampleLevel(frame_copy, filtered, at + vec2<f32>(d.x, d.y), lod).a
        + textureSampleLevel(frame_copy, filtered, at + vec2<f32>(-d.x, d.y), lod).a
        + textureSampleLevel(frame_copy, filtered, at + vec2<f32>(d.x, -d.y), lod).a
        + textureSampleLevel(frame_copy, filtered, at + vec2<f32>(-d.x, -d.y), lod).a);
}

// A height of her surface as filtered: its premultiplied blue over its alpha, 0 where there is next to none.
fn height_at(q: vec4<f32>) -> f32 {
    return select(0.0, q.b / q.a, q.a > 0.02);
}

// The height at a point as an arm may have it: where the surface is flat, as an arm is laid on it. A lock of hair drawn
// larger than its atlas has it (Catmull-Rom) reads as high at its edge, but is rounded there; nearly clear, any may.
fn arm_at(q: vec4<f32>) -> f32 {
    return select(0.0, q.b / q.a, q.a > 0.5 && all(abs(q.rg / q.a - 0.5) < vec2<f32>(0.01)));
}

@vertex
fn light_vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(select(-1.0, 3.0, i == 1u), select(-1.0, 3.0, i == 2u), 0.0, 1.0);
}

@fragment
fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = at.xy / u.size.xy;
    let toward = u.toward.xy;
    var r: Read;
    r.figure = textureLoad(frame_copy, vec2<i32>(at.xy), 0);
    r.place = uv;
    if (u.key.x > 0.0 || u.key.y > 0.0) {
        // One sample each way: at this level a texel is about half the reach, and filtering between texels blurs it
        // over about the reach.
        let o = u.key_reach.x / u.size.xy;
        let lod = u.key_reach.y;
        r.slope = vec2<f32>(textureSampleLevel(frame_copy, filtered, uv + vec2<f32>(o.x, 0.0), lod).a - textureSampleLevel(frame_copy, filtered, uv - vec2<f32>(o.x, 0.0), lod).a,
            textureSampleLevel(frame_copy, filtered, uv + vec2<f32>(0.0, o.y), lod).a - textureSampleLevel(frame_copy, filtered, uv - vec2<f32>(0.0, o.y), lod).a);
        if (u.shadow.x > 0.0) {
            // Her surface at the pixel, drawn from the package's light atlas: normal xy, height, premultiplied.
            let s = textureLoad(surface, vec2<i32>(at.xy), 0);
            if (s.a > 0.02) {
                r.has_surface = true;
                r.ground.normal = (s.rg / s.a) * 2.0 - 1.0;
                let h0 = s.b / s.a;
                r.ground.height = h0;
                let skin = 1.0 - smoothstep(0.66, 0.72, h0);
                for (var i = 1; i <= 12; i++) {
                    let f = f32(i) / 12.0;
                    // On skin the heights are read unblurred: blurred, hair's height mixed with the skin's passes for a collar's.
                    let there = uv + toward * (u.shadow.y * f) / u.size.xy;
                    let hq = height_at(textureSampleLevel(surface, filtered, there, (0.5 + 2.5 * f) * (1.0 - skin)));
                    var most = hq;
                    if (skin > 0.0 && hq - h0 - u.shadow.z * f > 0.03) {
                        // Hair's soft edge over a garment reads as some height between the two, a collar's: what is about it tells.
                        let o = vec2<f32>(max(1.0, u.size.y / 1000.0)) / u.size.xy;
                        for (var k = 0; k < 8; k++) {
                            let back = select(-1.0, 1.0, k % 2 == 0);
                            let way = select(vec2<f32>(select(0.0, 2.5, k < 6), select(2.5, 0.0, k < 6)) * back, vec2<f32>(select(-1.0, 1.0, k < 2), back), k < 4);
                            most = max(most, height_at(textureSampleLevel(surface, filtered, there + o * way, 0.0)));
                        }
                    }
                    r.ground.ahead[i - 1] = hq;
                    r.ground.ahead_most[i - 1] = most;
                }
                if (u.hair.x > 0.0) {
                    let moved = toward * u.hair.y / u.size.xy;
                    for (var j = 0; j < 2; j++) {
                        let there = uv + moved * select(1.0, 0.5, j == 0);
                        let height = height_at(textureSampleLevel(surface, filtered, there, 2.5));
                        var most = height;
                        if (height > 0.72) {
                            // A modelled arm's blurred edge goes down through hair's height: what is about it tells it from hair.
                            most = max(most, arm_at(textureSampleLevel(surface, filtered, there, 0.0)));
                            for (var k = 0; k < 4; k++) {
                                let way = 2.0 * vec2<f32>(select(-1.0, 1.0, k < 2), select(-1.0, 1.0, k % 2 == 0));
                                most = max(most, arm_at(textureSampleLevel(surface, filtered, there + way / u.size.xy, 0.0)));
                            }
                        }
                        r.ground.hair_ahead[j] = height;
                        r.ground.hair_ahead_most[j] = most;
                    }
                }
                r.ground.about = h0;
                if (smoothstep(0.905, 0.915, h0) > 0.0) {
                    // The edge of one layer over another can read as high, a pixel or two wide.
                    r.ground.about = height_at(textureSampleLevel(surface, filtered, uv, 3.0));
                }
            }
        }
    }
    if (u.rim.x > 0.0) {
        r.toward = coverage(uv + toward * u.rim.y / u.size.xy, u.rim.w);
        r.near = coverage(uv, u.rim.w);
    }
    if (u.glow.x > 0.0) {
        r.far = coverage(uv, u.glow.z);
    }
    if (u.atmosphere.x > 0.0 || u.atmosphere.y > 0.0) {
        r.behind = behind(at.xy);
        r.wide = textureSampleLevel(frame_copy, filtered, uv, 6.0).a;
    }
    return lit(r);
}
