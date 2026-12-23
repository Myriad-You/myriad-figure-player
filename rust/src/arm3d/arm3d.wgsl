// The modelled gesture arm's shaders (figure's `arm3dShaders.ts`), as wgpu runs them. Positions
// are on the playback canvas (`size`), depth toward the viewer; textures are straight (not
// premultiplied) and every output is premultiplied.
//
// Against the WebGL ones: clip depth here runs 0…1 (GL's −1…1 is halved and shifted). What GL's
// `texture` reads, mipmapped, is read here at the level its own derivatives give (`textureSample`,
// the GPU working the level out as the web's does, not from derivatives taken apart), in uniform
// control flow (first thing, while every fragment of the quad is here); what `textureLod` reads,
// at the level it names. (A picture without levels reads alike either way, its sampler's filters
// alike near and far: `textureSampleLevel` at 0 where WGSL's control flow wants it, as the ground's
// cut past the cap's return.)
//
// The arm's own target keeps its rows as GL's framebuffer does, counted up from the bottom (`rows`
// −1 for what is drawn into it): drawn upside down, each edge meets the samples and the
// rasterizer's rules as the web's does (a pixel's four samples lie mirrored against a top-down
// target's, and an edge's share of them with them), and a fragment's position there is GL's
// `gl_FragCoord`. Her canvas is drawn upside down too (`render::SAMPLES`), and what reads the arm's
// target there (`laid`) reads it as the web's composite reads `gl_FragCoord`; her surface for the
// light, as kept, has its rows from the top, and `laid` turns the arm's rows back there.

struct Arm {
    // size.xy, push, depth
    size: vec4<f32>,
    // back, fold, rest, unlined
    a: vec4<f32>,
    solid: vec4<f32>,
    mask_rect: vec4<f32>,
    // fade_top, rest_end, open, lined
    b: vec4<f32>,
    // band (from, to, 0 none, 1 changed over at its edge, 2 gone over into), ink
    band: vec4<f32>,
    band_b: vec4<f32>,
    band_c: vec4<f32>,
    // also.xy, ground_on (near, exact)
    c: vec4<f32>,
    // elbow on (own, b, c), unused
    elbow_on: vec4<f32>,
    // line.rgb, alpha
    line: vec4<f32>,
    ground_rect: vec4<f32>,
    to_drawn0: vec4<f32>,
    to_drawn1: vec4<f32>,
    // hanging, rest_near, hand_hang, hand_rest
    h: vec4<f32>,
    // rest_shown, exact, near, has_full
    i: vec4<f32>,
    // lit.rgb, plain_wrist
    lit: vec4<f32>,
    // shade.rgb, unworn
    shade: vec4<f32>,
    // wrist tone.rgb, flat_hand
    wrist: vec4<f32>,
    full_map: vec4<f32>,
    pic_map: vec4<f32>,
    // to_view.xy, rows, whole solid
    j: vec4<f32>,
    row0: vec4<f32>,
    row1: vec4<f32>,
    axis: vec4<f32>,
    // pixel.xy, step.xy
    pixel: vec4<f32>,
    // sigma, reach, feet, glow (the composite's)
    k: vec4<f32>,
    hole_tone: vec4<f32>,
    skin: vec4<f32>,
    tone: vec4<f32>,
    // sides.xy, origin.xy
    sides: vec4<f32>,
    foot: array<vec4<f32>, 8>,
    // −1 drawn upside down (the arm's own target, her canvas: rows up from the bottom), 1 the right way up, 0 where only a
    // full-canvas pass laying the drawn hand into the arm's own target reads it (as −1 there); yzw unused
    rows: vec4<f32>,
    // The forearm back to the drawing: cos, sin, x, y
    to_fore: vec4<f32>,
    // Which side of the drawn elbow is the upper arm's: n·p + c over 0; w unused
    upper: vec4<f32>,
    // The drawn upper arm: its shoulder.xy, its elbow.xy
    ground_bone: vec4<f32>,
    // The sleeve's: 0, 0, ground_reach, skin_end. The hand's: away.xy, 0, 0. The whole drawn hand's: away.x, grows, 0, 0
    away: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: Arm;
@group(0) @binding(1) var repeat_s: sampler;
@group(0) @binding(2) var clamp_s: sampler;
@group(0) @binding(3) var t0: texture_2d<f32>;
@group(0) @binding(4) var t1: texture_2d<f32>;
@group(0) @binding(5) var t2: texture_2d<f32>;
@group(0) @binding(6) var t3: texture_2d<f32>;
@group(0) @binding(7) var t4: texture_2d<f32>;
@group(0) @binding(8) var t5: texture_2d<f32>;
@group(0) @binding(9) var t6: texture_2d<f32>;
@group(0) @binding(10) var t7: texture_2d<f32>;
@group(0) @binding(11) var t8: texture_2d<f32>;
@group(0) @binding(12) var t9: texture_2d<f32>;
@group(0) @binding(13) var t10: texture_2d<f32>;
@group(0) @binding(14) var t11: texture_2d<f32>;

// Clip y for `y` canvas rows down from the top, turned over (by `rows`) into the arm's own target.
fn clip_y(y: f32) -> f32 {
    return (1.0 - y / u.size.y * 2.0) * u.rows.x;
}

fn project(p: vec3<f32>) -> vec4<f32> {
    let z = (u.a.x - p.z) / u.size.w;
    return vec4<f32>(p.x / u.size.x * 2.0 - 1.0, clip_y(p.y), z * 0.5 + 0.5, 1.0);
}

// ---- The sleeve (`SLEEVE_VS`, `SLEEVE_FS`). Its textures: t0 the sleeve, t1 its arm mask, t2
// lifted, t3 the ground's cut, t4 the shoulder cap, t5/t6 another gesture's sleeve and lifted, t7/t8
// a third's, t9 its elbow's own, t10/t11 the others' elbows.

struct SleeveIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) pic: vec2<f32>,
    @location(4) own: vec2<f32>,
}

struct SleeveOut {
    @builtin(position) at: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) v: f32,
    @location(3) pic: vec2<f32>,
    @location(4) on: vec2<f32>,
    @location(5) own: vec2<f32>,
}

@vertex
fn sleeve_vs(i: SleeveIn) -> SleeveOut {
    var o: SleeveOut;
    // The upper arm set back (in depth only) under a forearm folded over it, into the elbow.
    o.at = project(i.pos + i.nrm * u.size.z - vec3<f32>(0.0, 0.0, u.a.y * (1.0 - smoothstep(0.42, 0.5, i.uv.y))));
    o.uv = i.uv;
    o.nrm = i.nrm;
    o.v = i.uv.y;
    o.pic = i.pic;
    o.on = (i.pos + i.nrm * u.size.z).xy;
    o.own = i.own;
    return o;
}

fn cloth_of(tex: texture_2d<f32>, lifted: texture_2d<f32>, elbow: texture_2d<f32>, has_elbow: f32, band: vec3<f32>, uv: vec2<f32>, own: vec2<f32>) -> vec3<f32> {
    // (2, a bust's plain cloth: the one goes over into the other along the arm, no cut across it.)
    let begun = select(smoothstep(band.x - 0.015, band.x, uv.y), smoothstep(band.x, band.x + 0.04, uv.y), band.z > 1.5);
    let off = min(band.z, 1.0) * (1.0 - smoothstep(0.55, 0.995, u.a.z)) * begun * (1.0 - smoothstep(band.y, band.y + 0.015, uv.y));
    let mine = step(1.5, uv.x) * has_elbow * (1.0 - smoothstep(0.9, 0.995, u.a.z));
    let e = textureSample(elbow, repeat_s, own).rgb;
    return mix(mix(textureSample(tex, repeat_s, uv).rgb, textureSample(lifted, repeat_s, uv).rgb, off), e, mine);
}

fn cloth(uv: vec2<f32>, own: vec2<f32>) -> vec3<f32> {
    var c = cloth_of(t0, t2, t9, u.elbow_on.x, u.band.xyz, uv, own);
    let b = cloth_of(t5, t6, t10, u.elbow_on.y, u.band_b.xyz, uv, own);
    let cc = cloth_of(t7, t8, t11, u.elbow_on.z, u.band_c.xyz, uv, own);
    c = mix(c, b, select(0.0, u.c.x, u.c.x > 0.0));
    c = mix(c, cc, select(0.0, u.c.y, u.c.y > 0.0));
    return c;
}

// The cuff's cloth at its palest round the rim.
fn pale() -> vec3<f32> {
    var hi = vec3<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let t = textureSampleLevel(t0, repeat_s, vec2<f32>(f32(i) / 8.0, 0.93), 3.0).rgb;
        if (dot(t, vec3<f32>(1.0)) > dot(hi, vec3<f32>(1.0))) {
            hi = t;
        }
    }
    return hi;
}

@fragment
fn sleeve_fs(i: SleeveOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Sampled first, while every fragment of the quad is here.
    let m = (i.pic - u.mask_rect.xy) / u.mask_rect.zw;
    let mask_a = textureSample(t1, clamp_s, m).a;
    let cap = textureSample(t4, clamp_s, m);
    // (The end face's, what the sleeve wears at its end beside it; its outline's, its own.)
    let c0 = cloth(select(i.uv, vec2<f32>(i.uv.x, 0.997), i.v > 1.005 && u.solid.a <= 0.0), i.own);
    let nz = normalize(i.nrm).z;
    let rest = u.a.z;
    var unlined = smoothstep(0.9, 0.995, rest);
    unlined = max(unlined, u.a.w);
    let upper_face = smoothstep(0.2, 0.5, nz) * (1.0 - smoothstep(u.b.y, u.b.y + 0.02, i.v));
    let in_picture = step(0.0, i.pic.x) * step(i.pic.x, 1.0) * step(0.0, i.pic.y) * step(i.pic.y, 1.0);
    let hang = smoothstep(0.985, 1.0, rest);
    var a = max(smoothstep(0.0, u.b.x, i.v), max(smoothstep(0.2, 0.8, rest), upper_face) * smoothstep(0.0, 0.03, i.v)) * mix(1.0, in_picture, hang);
    let in_mask = step(0.0, m.x) * step(m.x, 1.0) * step(0.0, m.y) * step(m.y, 1.0);
    a *= mix(1.0, mask_a * in_mask, hang * smoothstep(u.b.y - 0.02, u.b.y + 0.02, i.v));
    // The shoulder's cap (its v below the sleeve's): the portrait's own picture of the arm there.
    if (i.v < -0.5) {
        if (u.solid.a > 0.0) {
            discard;
        }
        let t = cap * in_mask;
        let ca = t.a * i.uv.x;
        if (ca < 0.004) {
            discard;
        }
        return vec4<f32>(t.rgb * ca, ca);
    }
    var edge = 0.0;
    if (u.c.z > 0.0) {
        let gp = (vec2<f32>(dot(u.to_drawn0.xyz, vec3<f32>(i.on, 1.0)), dot(u.to_drawn1.xyz, vec3<f32>(i.on, 1.0))) - u.ground_rect.xy) / u.ground_rect.zw;
        let mm = 24.0 / u.ground_rect.zw;
        let in_g = step(-mm.x, gp.x) * step(gp.x, 1.0 + mm.x) * step(-mm.y, gp.y) * step(gp.y, 1.0 + mm.y);
        // (Without levels, as the web's: read at 0, past the cap's return where control flow is no longer uniform.)
        var cut = textureSampleLevel(t3, clamp_s, gp, 0.0).rgb * in_g * vec3<f32>(1.0, u.c.zw);
        // A bust's coming near, the cut of its upper arm and elbow closes in on the drawn upper arm from `away.z` about it, its
        // edge solid all the way: faded out instead, the sleeve's end past the elbow stood see-through for a few frames of every
        // lift. (All of it once held there. Its forearm, which may still be on its way with the elbow there, is faded; a standing
        // figure's arm is, all of it: `away.z` 0.)
        let q = gp * u.ground_rect.zw + u.ground_rect.xy - u.ground_bone.xy;
        let bone = u.ground_bone.zw - u.ground_bone.xy;
        let off = length(q - bone * clamp(dot(q, bone) / max(1e-6, dot(bone, bone)), 0.0, 1.0)) - u.away.z * (1.0 - u.c.z);
        let gone = max(smoothstep(-1.5, 1.5, off), step(1.0, u.c.z));
        let closes = step(0.5, u.away.z) * (1.0 - smoothstep(0.5, 0.65, i.v));
        let rim = cut.r * smoothstep(-6.0, -3.0, off) * (1.0 - gone) * closes;
        cut.r *= mix(u.c.z, gone, closes);
        var fore = cut.b;
        // The forearm's goes with the forearm, which sways where it is held: standing still, it would cut into the cuff.
        // Where that wears what is drawn of the upper arm, only over the drawing: past it, it would show a shard of that.
        if (i.v >= 0.5) {
            let there = vec2<f32>(dot(u.to_fore.xyz, vec3<f32>(i.on.x, -i.on.y, 1.0)), dot(u.to_fore.yxw, vec3<f32>(i.on, 1.0)));
            let fp = (there - u.ground_rect.xy) / u.ground_rect.zw;
            let own = textureSampleLevel(t3, clamp_s, fp, 0.0).b * step(0.0, fp.x) * step(fp.x, 1.0) * step(0.0, fp.y) * step(fp.y, 1.0) * u.c.w;
            fore = max(own, cut.b * smoothstep(0.0, 8.0, dot(u.upper.xyz, vec3<f32>(there, 1.0))));
        }
        // (The tube's far side is gone before its near one: dark, it would show through along the cut as a line.)
        a *= (1.0 - cut.r) * max(0.0, 1.0 - fore * select(4.0, 1.0, front));
        edge = max(cut.g, rim);
    }
    // The outline takes the fabric's own colour, darkened.
    if (u.solid.a > 1.5) {
        let la = a * (1.0 - unlined);
        return vec4<f32>(mix(u.solid.rgb, c0 * u.band.w, 0.75) * la, la);
    }
    // A mark (the upper arm's stencil): only where it is all but solid.
    if (u.solid.a > 0.0) {
        if (a < 0.5) {
            discard;
        }
        return vec4<f32>(u.solid.rgb * a, a);
    }
    var c = c0;
    c *= mix(mix(0.82, 1.0, smoothstep(-0.2, 0.6, nz)), 1.0, smoothstep(0.9, 0.995, rest));
    let open = u.b.z;
    let lined = u.b.w;
    if (!front) {
        var lo = vec3<f32>(1.0);
        var avg = vec3<f32>(0.0);
        for (var k = 0; k < 8; k++) {
            let t = textureSampleLevel(t0, repeat_s, vec2<f32>(f32(k) / 8.0, open - 0.035), 0.0).rgb;
            if (dot(t, vec3<f32>(1.0)) < dot(lo, vec3<f32>(1.0))) {
                lo = t;
            }
            avg += t / 8.0;
        }
        var into: vec3<f32>;
        if (lined > 0.5) {
            into = pale() * mix(vec3<f32>(0.8, 0.7, 0.66), vec3<f32>(0.93, 0.86, 0.81), smoothstep(open - 0.07, open, i.v));
        } else {
            into = mix(lo, avg, 0.45) * mix(0.3, 0.68, smoothstep(open - 0.07, open, i.v));
        }
        c = mix(c, into, smoothstep(open - 0.4, open - 0.3, i.v));
        a *= smoothstep(0.15, 0.3, i.v);
    } else if (i.v > 1.005) {
        let rim = textureSampleLevel(t0, repeat_s, vec2<f32>(i.uv.x, 0.93), 3.0).rgb;
        if (i.v < 1.02) {
            c = mix(u.line.rgb, rim * 0.4, 0.75);
        } else if (lined > 0.5 && i.v > 1.055) {
            c = pale() * mix(vec3<f32>(0.95, 0.88, 0.83), vec3<f32>(0.82, 0.72, 0.68), smoothstep(1.06, 1.1, i.v));
        } else {
            c = rim * mix(vec3<f32>(1.0), select(vec3<f32>(0.62), vec3<f32>(0.95, 0.88, 0.83), lined > 0.5), smoothstep(1.025, 1.05, i.v));
        }
        // Where a bust's sleeve wears the drawn wrist's skin up to its end (a cuff drawn short of it, or its mouth seen
        // into), the end is that skin too: in the cloth's colour it would stand round the wrist as a dark band, apart from
        // the cuff. (No darker than half as deep again as its shade: past that, a brown or a wine-red cloth lies the same way.)
        let from_lit = u.skin.rgb - c0;
        let to_shade = u.skin.rgb - u.shade.rgb;
        let skin = 1.0 - smoothstep(0.03, 0.055, length(from_lit - to_shade * clamp(dot(from_lit, to_shade) / max(1e-4, dot(to_shade, to_shade)), 0.0, 1.5)));
        c = mix(c, c0, skin * u.away.w);
    }
    c = mix(c, mix(u.line.rgb, c * 0.4, 0.75), edge);
    return vec4<f32>(c * a, a);
}

// ---- The wrist and hand (`HAND_VS`, `HAND_FS`): t0 the hand, t1 the arm mask (hanging), t2 the
// gesture's layer, t3 the whole drawn hand.

struct HandIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) pic: vec2<f32>,
    @location(4) wt: f32,
    @location(5) hang_pic: vec2<f32>,
    @location(6) hang_wt: f32,
    @location(7) along: f32,
    @location(8) face: f32,
}

struct HandOut {
    @builtin(position) at: vec4<f32>,
    @location(0) nrm: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) pic: vec2<f32>,
    @location(3) wt: f32,
    @location(4) hang_pic: vec2<f32>,
    @location(5) hang_wt: f32,
    @location(6) along: f32,
    @location(7) face: f32,
}

@vertex
fn hand_vs(i: HandIn) -> HandOut {
    var o: HandOut;
    // Brought forward (in depth only) over the elbow a folded forearm lies across.
    o.at = project(i.pos + i.nrm * u.size.z + vec3<f32>(0.0, 0.0, u.a.y));
    o.nrm = i.nrm;
    o.uv = i.uv;
    o.pic = i.pic;
    o.wt = i.wt;
    o.hang_pic = i.hang_pic;
    o.hang_wt = i.hang_wt;
    o.along = i.along;
    o.face = i.face;
    return o;
}

@fragment
fn hand_fs(i: HandOut) -> @location(0) vec4<f32> {
    let fp = i.pic * u.full_map.zw + u.full_map.xy;
    let hung_s = textureSample(t1, clamp_s, i.hang_pic);
    let t_s = textureSample(t0, clamp_s, i.pic);
    let full = textureSample(t3, clamp_s, fp);
    var al = u.line.a;
    let on_mask = step(0.0, i.hang_pic.x) * step(i.hang_pic.x, 1.0) * step(0.0, i.hang_pic.y) * step(i.hang_pic.y, 1.0);
    let hung = hung_s * on_mask;
    let hang_hand = u.h.z * step(-1.5, i.uv.y) * u.h.w;
    al *= mix(1.0, hung.a, hang_hand * max(u.i.x, smoothstep(0.75, 0.98, u.h.w)));
    let in01 = step(vec2<f32>(0.0), i.pic) * step(i.pic, vec2<f32>(1.0));
    let in_pic = in01.x * in01.y;
    let differs = textureSampleLevel(t2, clamp_s, i.pic, 2.0).a * in_pic;
    let hand2 = textureSampleLevel(t0, clamp_s, i.pic, 2.0).a;
    let drawn_here = max(smoothstep(0.03, 0.25, hand2 * in_pic) * smoothstep(0.03, 0.2, differs), smoothstep(0.5, 0.9, differs));
    let edge = min(fp, 1.0 - fp);
    let fin = u.i.w * smoothstep(0.0, 0.04, min(edge.x, edge.y));
    let worn = select(1.0, 1.0 - u.lit.w, i.uv.y < -1.5);
    let exact = u.i.y;
    // Skin there, or skin in shadow (off the hand's lit tone the way its shade lies).
    let to_shade = u.lit.rgb - u.shade.rgb;
    let from_lit = u.lit.rgb - full.rgb;
    let off_skin = length(from_lit - to_shade * max(0.0, dot(from_lit, to_shade) / max(1e-4, dot(to_shade, to_shade))));
    let cut_out = smoothstep(0.35, 0.65, t_s.a * in_pic);
    // Away from where it was drawn (`away.x`: on its way up to it) what the drawing has beside the hand is not what is
    // behind it there: the hand alone, else it brings pieces of the cuff, the hair and the coat along. The wrist wears none
    // of the drawing (`away.y`) while the forearm is still at another angle to the hand than drawn: the drawn one would lie
    // aslant in it. (A bare forearm's too: what its picture has besides skin is mostly the body's clothes at
    // its edges.) (Skin the cut-out misses, a shadow on the palm, stays where the hand is mostly about it, and anything it
    // misses well within: past its edge, pale cloth is skin's colour here and there, and hung on it in shreds.)
    let wrist = i.uv.y < -1.5;
    let about = textureSampleLevel(t0, clamp_s, i.pic, 5.0).a;
    let within = max((1.0 - smoothstep(0.03, 0.06, off_skin)) * smoothstep(0.5, 0.6, about), smoothstep(0.8, 0.92, about));
    let alone = select(mix(1.0, max(cut_out, within), u.away.x), 1.0, wrist);
    let as_drawn = select(1.0, 1.0 - u.away.y, wrist);
    let held = exact * fin * full.a * worn * alone * as_drawn;
    if (i.uv.y >= -1.5) {
        al *= mix(1.0, drawn_here, exact * (1.0 - fin));
    }
    al *= mix(1.0, full.a, exact * fin * worn);
    // Nor what lies beside the drawn hand: a finger found a little off its drawn one would wear the hair or the cloth
    // there. (A finger only: the cut-out misses a palm's shadow. And a bust's: a standing figure's is found well enough,
    // and its cut-out misses more: `wrist.w`, a bust's hand as far as its whole drawing is laid under it.)
    // Skin stays: a palm seen past a curled finger.
    let of_hand = max(cut_out, 1.0 - smoothstep(0.06, 0.12, off_skin));
    al *= mix(1.0, of_hand, exact * fin * u.wrist.w * step(0.001, i.along));
    al *= mix(1.0, alone, exact * fin * worn);
    if (u.solid.a > 0.0) {
        let under = exact * smoothstep(0.85, 0.98, hand2) * t_s.a * in_pic * worn;
        return vec4<f32>(mix(mix(mix(u.solid.rgb, t_s.rgb, under), full.rgb, held), hung.rgb, hang_hand * hung.a) * al, al);
    }
    let n = normalize(i.nrm);
    let d = dot(n, normalize(vec3<f32>(-0.45, -0.55, 0.7)));
    let shade_c = u.shade.rgb;
    let lit = mix(u.lit.rgb, shade_c, 0.3);
    let shade = mix(shade_c, lit, 0.45);
    var toon = mix(shade, lit, smoothstep(-0.3, -0.05, d));
    let on_f = step(0.001, i.along);
    toon = mix(toon, mix(mix(shade_c, lit, 0.15), lit, smoothstep(-0.2, 0.15, d)), on_f);
    let rim = 1.0 - smoothstep(0.3, 0.92, abs(n.z));
    let end_on = smoothstep(0.45, 0.8, i.face);
    toon = mix(toon, shade_c * vec3<f32>(0.96, 0.86, 0.86) * vec3<f32>(0.9, 0.79, 0.79), rim * on_f * 0.95 * (1.0 - 0.8 * end_on));
    var t = t_s * in_pic;
    let lod = mix(3.0, 1.5, on_f);
    let e = smoothstep(0.4, 0.95, textureSampleLevel(t0, clamp_s, i.pic, lod).a * in_pic);
    let side_on = 1.0 - smoothstep(0.35, 0.75, abs(n.z));
    let ink = 1.0 - smoothstep(0.05, 0.2, dot(t.rgb - shade_c * 0.85, vec3<f32>(0.3, 0.59, 0.11)));
    let drop = on_f * (0.35 + 0.65 * side_on);
    var w = t.a * e * i.wt * (1.0 - ink * max(drop, 1.0 - u.i.z));
    // Between gestures the drawing only as near as the hand still is to it.
    w *= 1.0 - u.shade.w;
    let inside = smoothstep(0.85, 0.98, hand2);
    w = max(w, exact * max(inside, smoothstep(0.5, 0.95, t.a)) * t.a);
    let hang_level = textureSampleLevel(t1, clamp_s, i.hang_pic, 3.0).a;
    if (i.uv.y < -1.5) {
        let side = 1.0 - smoothstep(0.15, 0.7, abs(n.z));
        toon = mix(u.wrist.rgb, mix(shade_c, u.wrist.rgb, 0.45), 1.0 - smoothstep(-0.3, -0.05, d));
        toon = mix(toon, shade_c * vec3<f32>(0.93, 0.85, 0.84), max(i.uv.x * 0.85, side * 0.32));
        toon = mix(toon, u.wrist.rgb, smoothstep(0.45, 0.8, -2.0 - i.uv.y));
        let h = hung_s;
        var hw = h.a * smoothstep(0.4, 0.95, hang_level) * i.hang_wt * u.h.y;
        hw *= on_mask;
        let rw = w * (1.0 - u.h.x) * worn * as_drawn;
        w = rw + hw * (1.0 - rw);
        if (w > 0.0) {
            t = vec4<f32>((t.rgb * rw + h.rgb * hw * (1.0 - rw)) / w, t.a);
        }
    } else {
        w = mix(w, 1.0, hang_hand * hung.a);
        t = vec4<f32>(mix(t.rgb, hung.rgb, hang_hand * hung.a), t.a);
    }
    toon = mix(toon, toon * vec3<f32>(1.0, 0.86, 0.84), smoothstep(0.72, 0.97, i.along) * 0.75);
    let joint = max(1.0 - smoothstep(0.004, 0.02, abs(i.along - 0.3333)), 0.7 * (1.0 - smoothstep(0.004, 0.018, abs(i.along - 0.6667))));
    toon = mix(toon, shade_c * vec3<f32>(0.82, 0.68, 0.66), joint * smoothstep(0.45, 0.8, n.z) * step(0.01, i.along) * 0.35);
    return vec4<f32>(mix(mix(toon, t.rgb, w), full.rgb, held) * al, al);
}

// ---- A drawing laid on the arm (`HELD_VS`, `HELD_FS`): t0.

struct HeldOut {
    @builtin(position) at: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn held_vs(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>) -> HeldOut {
    var o: HeldOut;
    o.at = vec4<f32>(pos.x / u.size.x * 2.0 - 1.0, clip_y(pos.y), 0.5, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn held_fs(i: HeldOut) -> @location(0) vec4<f32> {
    let c = textureSample(t0, clamp_s, i.uv);
    // A mark: only where the picture is that solid.
    if (c.a < u.solid.a) {
        discard;
    }
    let a = c.a * u.line.a;
    return vec4<f32>(c.rgb * a, a);
}

// ---- A full-screen triangle (`FULL_VS`).

@vertex
fn full_vs(@builtin(vertex_index) id: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((id << 1u) & 2u), f32(id & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.5, 1.0);
}

// ---- The whole drawn hand where it was drawn, carried with the hand (`WHOLE_FS`): t0 the hand's
// cut-out, t1 the whole drawn hand.

@fragment
fn whole_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    // (In the arm's target, its rows up from the bottom: the rows there are less the row is the row down. On her
    // surface as kept (`rows` 1) they count down from the top, from where her canvas starts in it.)
    let local = at.xy - u.sides.zw;
    let p = vec3<f32>(vec2<f32>(local.x, select(u.j.z - local.y, local.y, u.rows.x > 0.0)) * u.j.xy, 1.0);
    let q = vec2<f32>(dot(u.row0.xyz, p), dot(u.row1.xyz, p));
    let uv = (q - u.pic_map.xy) * u.pic_map.zw;
    // Coming on (`i.y`) a bust's (`away.y`) grows down from the palm to the wrist, solid but for its very start: faded in,
    // the cuff showed through its heel.
    let t = dot(q - u.axis.xy, u.axis.zw) / dot(u.axis.zw, u.axis.zw);
    let start = max(0.6 * (1.0 - u.i.y), 0.1 * u.away.x);
    let grown = smoothstep(start - 0.12, start, t) * mix(1.0, u.i.y, smoothstep(0.6, 0.9, t)) * smoothstep(0.0, 0.25, u.i.y);
    let along = mix(smoothstep(-0.12, 0.0, t) * u.i.y, grown, u.away.y);
    let fp = uv * u.full_map.zw + u.full_map.xy;
    let edge = min(fp, 1.0 - fp);
    let c = textureSample(t1, clamp_s, fp);
    let in01 = step(vec2<f32>(0.0), uv) * step(uv, vec2<f32>(1.0));
    let a = along * smoothstep(0.0, 0.04, min(edge.x, edge.y)) * smoothstep(0.5, 0.9, textureSample(t0, clamp_s, uv).a) * c.a * in01.x * in01.y;
    if (u.j.w > 0.0) {
        if (a < 0.5) {
            discard;
        }
        return vec4<f32>(1.0);
    }
    return vec4<f32>(c.rgb * a, a);
}

// ---- The gap shadow between fingers and the small holes the hand closes (`GAP_FS`): t0 the
// arm's own target, t1 what the hand covers.

fn gap_fill(uv: vec2<f32>) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    var w = 0.0;
    let step_ = u.pixel.zw;
    for (var a = 0; a < 16; a++) {
        let th = f32(a) * 0.392699;
        let dir = vec2<f32>(cos(th), sin(th));
        for (var i = 1; i <= 28; i++) {
            let d = u.k.y * f32(i) / 28.0;
            if (textureSampleLevel(t1, clamp_s, uv + dir * d * step_, 0.0).a < 0.5) {
                continue;
            }
            let c = textureSampleLevel(t0, clamp_s, uv + dir * (d + 3.0) * step_, 0.0);
            if (c.a > 0.9) {
                let col = c.rgb / c.a;
                let e = col - u.skin.rgb;
                let k = exp(-dot(e, e) * 12.0) / d;
                s += col * k;
                w += k;
            }
            break;
        }
    }
    return select(u.hole_tone.rgb, mix(u.hole_tone.rgb, s / w, 0.85), w > 1e-4);
}

@fragment
fn gap_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = at.xy * u.pixel.xy;
    let step_ = u.pixel.zw;
    let sigma = u.k.x;
    let own = textureSampleLevel(t1, clamp_s, uv, 0.0).a;
    var s = 0.0;
    var w = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let d = vec2<f32>(f32(x), f32(y)) * sigma * 0.7;
            let g = exp(-dot(d, d) / (2.0 * sigma * sigma));
            s += textureSampleLevel(t1, clamp_s, uv + d * step_, 0.0).a * g;
            w += g;
        }
    }
    let k = clamp((s / w - 0.6) / 0.2, 0.0, 1.0) * (1.0 - own) * 0.85;
    var wide = own < 0.5;
    for (var y = -3; y <= 3 && wide; y++) {
        for (var x = -3; x <= 3 && wide; x++) {
            if (x * x + y * y <= 10) {
                wide = textureSampleLevel(t1, clamp_s, uv + vec2<f32>(f32(x), f32(y)) * step_, 0.0).a < 0.5;
            }
        }
    }
    if (own < 0.5) {
        var open = 0;
        for (var a = 0; a < 16 && open <= 6 && (open == 0 || !wide); a++) {
            let th = f32(a) * 0.392699;
            let dir = vec2<f32>(cos(th), sin(th));
            var hit = false;
            for (var i = 1; i <= 14 && !hit; i++) {
                hit = textureSampleLevel(t1, clamp_s, uv + dir * u.k.y * f32(i) / 14.0 * step_, 0.0).a > 0.5;
            }
            if (!hit) {
                open++;
            }
        }
        if (open == 0 && wide) {
            let c = gap_fill(uv);
            return vec4<f32>(c.r, 1.0, c.g, c.b);
        }
        if (open <= 6 && !wide) {
            return vec4<f32>(k, 0.4, own, 1.0);
        }
    }
    return vec4<f32>(k, 0.0, own, 1.0);
}

// ---- Laid over the arm: the gap's shadow, a hole's skin (`GAP2_FS`): t0 the gap mask.

fn cores_at(c: vec2<f32>) -> i32 {
    var n = 0;
    for (var y = -9; y <= 9; y++) {
        for (var x = -9; x <= 9; x++) {
            if (x * x + y * y <= 81 && textureSampleLevel(t0, clamp_s, c + vec2<f32>(f32(x), f32(y)) * u.pixel.zw, 0.0).g > 0.7) {
                n++;
            }
        }
    }
    return n;
}

@fragment
fn gap2_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let min_core = 18;
    let uv = at.xy * u.pixel.xy;
    let step_ = u.pixel.zw;
    let m = textureSampleLevel(t0, clamp_s, uv, 0.0);
    var best = 99;
    var col = u.hole_tone.rgb;
    var at0 = vec2<f32>(0.0);
    for (var y = -6; y <= 6; y++) {
        for (var x = -6; x <= 6; x++) {
            let r = x * x + y * y;
            if (r > 36 || r >= best) {
                continue;
            }
            let n = textureSampleLevel(t0, clamp_s, uv + vec2<f32>(f32(x), f32(y)) * step_, 0.0);
            if (n.g > 0.7) {
                best = r;
                col = vec3<f32>(n.r, n.b, n.a);
                at0 = vec2<f32>(f32(x), f32(y)) * step_;
            }
        }
    }
    if (best < 99 && cores_at(uv + at0) < min_core && cores_at(uv) < min_core) {
        if (m.g > 0.7) {
            return vec4<f32>(u.tone.rgb * 0.85, 0.85);
        }
        best = 99;
    }
    if (m.g > 0.7) {
        return vec4<f32>(m.r, m.b, m.a, 1.0);
    }
    if (best <= 10 && m.b < 0.5) {
        return vec4<f32>(col, 1.0);
    }
    if (best < 99 && m.b < 0.5) {
        var clear = true;
        for (var t = 1; t < 6 && clear; t++) {
            clear = textureSampleLevel(t0, clamp_s, uv + at0 * f32(t) / 6.0, 0.0).b < 0.5;
        }
        if (clear) {
            return vec4<f32>(col, 1.0);
        }
    }
    if (best < 99 && m.b >= 0.5) {
        let a = mix(1.0, 0.6, clamp(f32(best - 25) / 11.0, 0.0, 1.0));
        return vec4<f32>(col * a, a);
    }
    if (m.g > 0.2) {
        var near = vec2<f32>(0.0);
        for (var y = -8; y <= 8; y++) {
            for (var x = -8; x <= 8; x++) {
                let r = x * x + y * y;
                if (r > 64) {
                    continue;
                }
                let d = vec2<f32>(f32(x), f32(y)) * step_;
                let n = textureSampleLevel(t0, clamp_s, uv + d, 0.0);
                if (n.g < 0.7) {
                    continue;
                }
                var clear = true;
                for (var t = 1; t < 8 && clear; t++) {
                    clear = textureSampleLevel(t0, clamp_s, uv + d * f32(t) / 8.0, 0.0).b < 0.5;
                }
                if (clear && r < best) {
                    best = r;
                    col = vec3<f32>(n.r, n.b, n.a);
                    near = d;
                }
            }
        }
        if (best < 99 && (cores_at(uv + near) >= min_core || cores_at(uv) >= min_core)) {
            return vec4<f32>(col, 1.0);
        }
    }
    return vec4<f32>(u.tone.rgb * m.r, m.r);
}

// ---- The arm's target laid on her (`COMPOSITE_FS`): t0 the arm, nothing below the picture's foot
// nor past its cut sides. `origin` is where her canvas starts in the frame drawn into.

@fragment
fn composite_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return glowed(laid(at), u.k.w) * u.line.a;
}

// On her surface for the light (`uFlat`): not its colours but flat, at an arm's height (`FIGURE_ARM_HEIGHT`)
// or a hand's (`FIGURE_HAND_HEIGHT`).
@fragment
fn surface_arm_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(vec2<f32>(128.0 / 255.0), 0.9, 1.0) * (laid(at).a * u.line.a);
}

@fragment
fn surface_hand_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(vec2<f32>(128.0 / 255.0), 1.0, 1.0) * (laid(at).a * u.line.a);
}

// The arm's target where it lies on her (before its presence); discarded below the picture's foot and past its cut sides.
// (The arm's target's rows count up from the bottom; her canvas's too (`rows` −1), as the web's composite reads
// `gl_FragCoord`; her surface's as kept down from the top.)
fn laid(at: vec4<f32>) -> vec4<f32> {
    let local = at.xy - u.sides.zw;
    var uv = vec2<f32>(local.x * u.pixel.x, 1.0 - local.y * u.pixel.y);
    var p = local * u.j.xy;
    if (u.rows.x < 0.0) {
        uv = local * u.pixel.xy;
        p = vec2<f32>(local.x, 1.0 / u.pixel.y - local.y) * u.j.xy;
    }
    let feet = i32(u.k.z);
    if (feet >= 2) {
        var foot = u.foot[0].y;
        for (var i = 1; i < 16; i++) {
            if (i >= feet) {
                break;
            }
            let a4 = u.foot[(i - 1) / 2];
            let b4 = u.foot[i / 2];
            let a = select(a4.xy, a4.zw, ((i - 1) % 2) == 1);
            let b = select(b4.xy, b4.zw, (i % 2) == 1);
            if (p.x >= a.x) {
                foot = select(b.y, mix(a.y, b.y, (p.x - a.x) / max(1e-4, b.x - a.x)), p.x <= b.x);
            }
        }
        if (p.y > foot) {
            discard;
        }
    }
    if (p.x < u.sides.x - u.j.x || p.x > u.sides.y + u.j.x) {
        discard;
    }
    return textureSampleLevel(t0, clamp_s, uv, 0.0);
}

// Lifted for glasses that add light to the room, as her layers are (`glowed` in rig.wgsl).
fn glowed(c: vec4<f32>, amount: f32) -> vec4<f32> {
    if (amount <= 0.0 || c.a <= 0.0) {
        return c;
    }
    let straight = clamp(c.rgb / c.a, vec3<f32>(0.0), vec3<f32>(1.0));
    let lift = 1.0 - straight;
    let lifted = straight + 0.3 * amount * lift * lift * lift;
    return vec4<f32>(lifted * c.a, c.a);
}
