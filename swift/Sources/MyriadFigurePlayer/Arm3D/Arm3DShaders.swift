import Foundation

/// The modelled gesture arm's shaders (`arm3dShaders.ts`; rust/src/arm3d/arm3d.wgsl) in Metal Shading Language. Positions
/// are on the playback canvas (`size`), depth toward the viewer; textures are straight (not premultiplied) and every
/// output is premultiplied.
///
/// As the Rust port's: clip depth runs 0…1 (GL's −1…1 halved and shifted). What GL's `texture` reads, mipmapped, is read
/// at the level its own derivatives give (`sample` without a level, the GPU working it out as the web's does, not from
/// derivatives taken apart), first thing, while every fragment of the quad is here; what `textureLod` reads, at the level
/// it names. (A picture without levels reads alike either way, its sampler's filters alike near and far: `level(0.0)` where
/// control flow is no longer uniform, as the ground's cut past the cap's return.)
///
/// The arm's own target keeps its rows as GL's framebuffer does, counted up from the bottom (`rows` −1 for what is drawn
/// into it): drawn upside down, each edge meets the samples and the rasterizer's rules as the web's does (a pixel's four
/// samples lie mirrored against a top-down target's, and an edge's share of them with them), and a fragment's position
/// there is GL's `gl_FragCoord`. Her frame keeps hers from the top; what reads the arm's target from it (`laid`) turns its
/// rows back. Textures `t0`…`t11` are bound at 0…11, the repeating
/// sampler at 0 and the clamped one at 1, the arm's uniforms (`Arm`) at fragment buffer 0 and vertex buffer 1, a mesh's
/// vertices (floats side by side) at vertex buffer 0.
extension Arm3D {
    enum Shaders {
        static let source = """
        #include <metal_stdlib>
        using namespace metal;

        struct Arm {
            float4 size;      // size.xy, push, depth
            float4 a;         // back, fold, rest, unlined
            float4 solid;
            float4 mask_rect;
            float4 b;         // fade_top, rest_end, open, lined
            float4 band;      // band (from, to, on), ink
            float4 band_b;
            float4 band_c;
            float4 c;         // also.xy, ground_on (near, exact)
            float4 elbow_on;  // elbow on (own, b, c), unused
            float4 line;      // line.rgb, alpha
            float4 ground_rect;
            float4 to_drawn0;
            float4 to_drawn1;
            float4 h;         // hanging, rest_near, hand_hang, hand_rest
            float4 i;         // rest_shown, exact, near, has_full
            float4 lit;       // lit.rgb, plain_wrist
            float4 shade;     // shade.rgb, unworn
            float4 wrist;     // wrist tone.rgb, flat_hand
            float4 full_map;
            float4 pic_map;
            float4 j;         // to_view.xy, rows, whole solid
            float4 row0;
            float4 row1;
            float4 axis;
            float4 pixel;     // pixel.xy, step.xy
            float4 k;         // sigma, reach, feet, glow (the composite's)
            float4 hole_tone;
            float4 skin;
            float4 tone;
            float4 sides;     // sides.xy, origin.xy
            float4 foot[8];
            float4 rows;      // −1 drawn upside down (the arm's own target, her canvas: rows up from the bottom), 1 the right way up, 0 where only a full-canvas pass laying the drawn hand into the arm's own target reads it (as −1 there); yzw unused
            float4 to_fore;   // the forearm back to the drawing: cos, sin, x, y
            float4 upper;     // which side of the drawn elbow is the upper arm's: n·p + c over 0; w unused
            float4 ground_bone; // the drawn upper arm: its shoulder.xy, its elbow.xy
            float4 away;      // the sleeve's: 0, 0, ground_reach, skin_end; the hand's: away.xy, 0, 0; the whole drawn hand's: away.x, grows, 0, 0
        };

        // Clip y for `y` canvas rows down from the top, turned over (by `rows`) into the arm's own target.
        float clip_y(float y, constant Arm &u) {
            return (1.0 - y / u.size.y * 2.0) * u.rows.x;
        }

        float4 project(float3 p, constant Arm &u) {
            float z = (u.a.x - p.z) / u.size.w;
            return float4(p.x / u.size.x * 2.0 - 1.0, clip_y(p.y, u), z * 0.5 + 0.5, 1.0);
        }

        // ---- The sleeve: t0 the sleeve, t1 its arm mask, t2 lifted, t3 the ground's cut, t4 the shoulder cap, t5/t6
        // another gesture's sleeve and lifted, t7/t8 a third's, t9 its elbow's own, t10/t11 the others' elbows.

        struct SleeveOut {
            float4 at [[position]];
            float2 uv;
            float3 nrm;
            float v;
            float2 pic;
            float2 on;
            float2 own;
        };

        vertex SleeveOut sleeveVertex(uint id [[vertex_id]], const device float *m [[buffer(0)]], constant Arm &u [[buffer(1)]]) {
            const device float *q = m + id * 12;
            float3 pos = float3(q[0], q[1], q[2]), nrm = float3(q[3], q[4], q[5]);
            float2 uv = float2(q[6], q[7]);
            SleeveOut o;
            // The upper arm set back (in depth only) under a forearm folded over it, into the elbow.
            o.at = project(pos + nrm * u.size.z - float3(0.0, 0.0, u.a.y * (1.0 - smoothstep(0.42, 0.5, uv.y))), u);
            o.uv = uv;
            o.nrm = nrm;
            o.v = uv.y;
            o.pic = float2(q[8], q[9]);
            o.on = (pos + nrm * u.size.z).xy;
            o.own = float2(q[10], q[11]);
            return o;
        }

        float3 cloth_of(texture2d<float> tex, texture2d<float> lifted, texture2d<float> elbow, sampler rs, float has_elbow, float3 band,
                        float2 uv, float2 own, constant Arm &u) {
            // (2, a bust's plain cloth: the one goes over into the other along the arm, no cut across it.)
            float begun = band.z > 1.5 ? smoothstep(band.x, band.x + 0.04, uv.y) : smoothstep(band.x - 0.015, band.x, uv.y);
            float off = min(band.z, 1.0) * (1.0 - smoothstep(0.55, 0.995, u.a.z)) * begun * (1.0 - smoothstep(band.y, band.y + 0.015, uv.y));
            float mine = step(1.5, uv.x) * has_elbow * (1.0 - smoothstep(0.9, 0.995, u.a.z));
            float3 e = elbow.sample(rs, own).rgb;
            float3 s = tex.sample(rs, uv).rgb;
            float3 l = lifted.sample(rs, uv).rgb;
            return mix(mix(s, l, off), e, mine);
        }

        // The cuff's cloth at its palest round the rim.
        float3 pale(texture2d<float> t0, sampler rs) {
            float3 hi = float3(0.0);
            for (int i = 0; i < 8; i++) {
                float3 t = t0.sample(rs, float2(float(i) / 8.0, 0.93), level(3.0)).rgb;
                if (dot(t, float3(1.0)) > dot(hi, float3(1.0))) {
                    hi = t;
                }
            }
            return hi;
        }

        fragment float4 sleeveFragment(SleeveOut v [[stage_in]], bool front [[front_facing]], constant Arm &u [[buffer(0)]],
                                       sampler rs [[sampler(0)]], sampler cs [[sampler(1)]],
                                       texture2d<float> t0 [[texture(0)]], texture2d<float> t1 [[texture(1)]], texture2d<float> t2 [[texture(2)]],
                                       texture2d<float> t3 [[texture(3)]], texture2d<float> t4 [[texture(4)]], texture2d<float> t5 [[texture(5)]],
                                       texture2d<float> t6 [[texture(6)]], texture2d<float> t7 [[texture(7)]], texture2d<float> t8 [[texture(8)]],
                                       texture2d<float> t9 [[texture(9)]], texture2d<float> t10 [[texture(10)]], texture2d<float> t11 [[texture(11)]]) {
            // Sampled first, while every fragment of the quad is here.
            float2 m = (v.pic - u.mask_rect.xy) / u.mask_rect.zw;
            float mask_a = t1.sample(cs, m).a;
            float4 cap = t4.sample(cs, m);
            // (The end face's, what the sleeve wears at its end beside it; its outline's, its own.)
            float2 on_cloth = v.v > 1.005 && u.solid.a <= 0.0 ? float2(v.uv.x, 0.997) : v.uv;
            float3 c0 = cloth_of(t0, t2, t9, rs, u.elbow_on.x, u.band.xyz, on_cloth, v.own, u);
            float3 cb = cloth_of(t5, t6, t10, rs, u.elbow_on.y, u.band_b.xyz, on_cloth, v.own, u);
            float3 cc = cloth_of(t7, t8, t11, rs, u.elbow_on.z, u.band_c.xyz, on_cloth, v.own, u);
            c0 = mix(c0, cb, select(0.0, u.c.x, u.c.x > 0.0));
            c0 = mix(c0, cc, select(0.0, u.c.y, u.c.y > 0.0));
            float nz = normalize(v.nrm).z;
            float rest = u.a.z;
            float unlined = smoothstep(0.9, 0.995, rest);
            unlined = max(unlined, u.a.w);
            float upper_face = smoothstep(0.2, 0.5, nz) * (1.0 - smoothstep(u.b.y, u.b.y + 0.02, v.v));
            float in_picture = step(0.0, v.pic.x) * step(v.pic.x, 1.0) * step(0.0, v.pic.y) * step(v.pic.y, 1.0);
            float hang = smoothstep(0.985, 1.0, rest);
            float a = max(smoothstep(0.0, u.b.x, v.v), max(smoothstep(0.2, 0.8, rest), upper_face) * smoothstep(0.0, 0.03, v.v)) * mix(1.0, in_picture, hang);
            float in_mask = step(0.0, m.x) * step(m.x, 1.0) * step(0.0, m.y) * step(m.y, 1.0);
            a *= mix(1.0, mask_a * in_mask, hang * smoothstep(u.b.y - 0.02, u.b.y + 0.02, v.v));
            // The shoulder's cap (its v below the sleeve's): the portrait's own picture of the arm there.
            if (v.v < -0.5) {
                if (u.solid.a > 0.0) {
                    discard_fragment();
                    return float4(0.0);
                }
                float4 t = cap * in_mask;
                float ca = t.a * v.uv.x;
                if (ca < 0.004) {
                    discard_fragment();
                    return float4(0.0);
                }
                return float4(t.rgb * ca, ca);
            }
            float edge = 0.0;
            if (u.c.z > 0.0) {
                float2 gp = (float2(dot(u.to_drawn0.xyz, float3(v.on, 1.0)), dot(u.to_drawn1.xyz, float3(v.on, 1.0))) - u.ground_rect.xy) / u.ground_rect.zw;
                float2 mm = 24.0 / u.ground_rect.zw;
                float in_g = step(-mm.x, gp.x) * step(gp.x, 1.0 + mm.x) * step(-mm.y, gp.y) * step(gp.y, 1.0 + mm.y);
                // (Without levels, as the web's: read at 0, past the cap's return where control flow is no longer uniform.)
                float3 cut = t3.sample(cs, gp, level(0.0)).rgb * in_g * float3(1.0, u.c.zw);
                // A bust's coming near, the cut of its upper arm and elbow closes in on the drawn upper arm from `away.z` about it, its
                // edge solid all the way: faded out instead, the sleeve's end past the elbow stood see-through for a few frames of every
                // lift. (All of it once held there. Its forearm, which may still be on its way with the elbow there, is faded; a standing
                // figure's arm is, all of it: `away.z` 0.)
                float2 q = gp * u.ground_rect.zw + u.ground_rect.xy - u.ground_bone.xy;
                float2 bone = u.ground_bone.zw - u.ground_bone.xy;
                float off = length(q - bone * clamp(dot(q, bone) / max(1e-6, dot(bone, bone)), 0.0, 1.0)) - u.away.z * (1.0 - u.c.z);
                float gone = max(smoothstep(-1.5, 1.5, off), step(1.0, u.c.z));
                float closes = step(0.5, u.away.z) * (1.0 - smoothstep(0.5, 0.65, v.v));
                float rim = cut.r * smoothstep(-6.0, -3.0, off) * (1.0 - gone) * closes;
                cut.r *= mix(u.c.z, gone, closes);
                float fore = cut.b;
                // The forearm's goes with the forearm, which sways where it is held: standing still, it would cut into the cuff.
                // Where that wears what is drawn of the upper arm, only over the drawing: past it, it would show a shard of that.
                if (v.v >= 0.5) {
                    float2 there = float2(dot(u.to_fore.xyz, float3(v.on.x, -v.on.y, 1.0)), dot(u.to_fore.yxw, float3(v.on, 1.0)));
                    float2 fp = (there - u.ground_rect.xy) / u.ground_rect.zw;
                    float own = t3.sample(cs, fp, level(0.0)).b * step(0.0, fp.x) * step(fp.x, 1.0) * step(0.0, fp.y) * step(fp.y, 1.0) * u.c.w;
                    fore = max(own, cut.b * smoothstep(0.0, 8.0, dot(u.upper.xyz, float3(there, 1.0))));
                }
                // (The tube's far side is gone before its near one: dark, it would show through along the cut as a line.)
                a *= (1.0 - cut.r) * max(0.0, 1.0 - fore * (front ? 1.0 : 4.0));
                edge = max(cut.g, rim);
            }
            // The outline takes the fabric's own colour, darkened.
            if (u.solid.a > 1.5) {
                float la = a * (1.0 - unlined);
                return float4(mix(u.solid.rgb, c0 * u.band.w, 0.75) * la, la);
            }
            // A mark (the upper arm's stencil): only where it is all but solid.
            if (u.solid.a > 0.0) {
                if (a < 0.5) {
                    discard_fragment();
                    return float4(0.0);
                }
                return float4(u.solid.rgb * a, a);
            }
            float3 c = c0;
            c *= mix(mix(0.82, 1.0, smoothstep(-0.2, 0.6, nz)), 1.0, smoothstep(0.9, 0.995, rest));
            float open = u.b.z;
            float lined = u.b.w;
            if (!front) {
                float3 lo = float3(1.0);
                float3 avg = float3(0.0);
                for (int k = 0; k < 8; k++) {
                    float3 t = t0.sample(rs, float2(float(k) / 8.0, open - 0.035), level(0.0)).rgb;
                    if (dot(t, float3(1.0)) < dot(lo, float3(1.0))) {
                        lo = t;
                    }
                    avg += t / 8.0;
                }
                float3 into;
                if (lined > 0.5) {
                    into = pale(t0, rs) * mix(float3(0.8, 0.7, 0.66), float3(0.93, 0.86, 0.81), smoothstep(open - 0.07, open, v.v));
                } else {
                    into = mix(lo, avg, 0.45) * mix(0.3, 0.68, smoothstep(open - 0.07, open, v.v));
                }
                c = mix(c, into, smoothstep(open - 0.4, open - 0.3, v.v));
                a *= smoothstep(0.15, 0.3, v.v);
            } else if (v.v > 1.005) {
                float3 rim = t0.sample(rs, float2(v.uv.x, 0.93), level(3.0)).rgb;
                if (v.v < 1.02) {
                    c = mix(u.line.rgb, rim * 0.4, 0.75);
                } else if (lined > 0.5 && v.v > 1.055) {
                    c = pale(t0, rs) * mix(float3(0.95, 0.88, 0.83), float3(0.82, 0.72, 0.68), smoothstep(1.06, 1.1, v.v));
                } else {
                    c = rim * mix(float3(1.0), select(float3(0.62), float3(0.95, 0.88, 0.83), lined > 0.5), smoothstep(1.025, 1.05, v.v));
                }
                // Where a bust's sleeve wears the drawn wrist's skin up to its end (a cuff drawn short of it, or its mouth seen
                // into), the end is that skin too: in the cloth's colour it would stand round the wrist as a dark band, apart from
                // the cuff. (No darker than half as deep again as its shade: past that, a brown or a wine-red cloth lies the same way.)
                float3 from_lit = u.skin.rgb - c0;
                float3 to_shade = u.skin.rgb - u.shade.rgb;
                float skin = 1.0 - smoothstep(0.03, 0.055, length(from_lit - to_shade * clamp(dot(from_lit, to_shade) / max(1e-4, dot(to_shade, to_shade)), 0.0, 1.5)));
                c = mix(c, c0, skin * u.away.w);
            }
            c = mix(c, mix(u.line.rgb, c * 0.4, 0.75), edge);
            return float4(c * a, a);
        }

        // ---- The wrist and hand: t0 the hand, t1 the arm mask (hanging), t2 the gesture's layer, t3 the whole drawn hand.

        struct HandOut {
            float4 at [[position]];
            float3 nrm;
            float2 uv;
            float2 pic;
            float wt;
            float2 hang_pic;
            float hang_wt;
            float along;
            float face;
        };

        vertex HandOut handVertex(uint id [[vertex_id]], const device float *m [[buffer(0)]], constant Arm &u [[buffer(1)]]) {
            const device float *q = m + id * 16;
            float3 pos = float3(q[0], q[1], q[2]), nrm = float3(q[3], q[4], q[5]);
            HandOut o;
            // Brought forward (in depth only) over the elbow a folded forearm lies across.
            o.at = project(pos + nrm * u.size.z + float3(0.0, 0.0, u.a.y), u);
            o.nrm = nrm;
            o.uv = float2(q[6], q[7]);
            o.pic = float2(q[8], q[9]);
            o.wt = q[10];
            o.hang_pic = float2(q[11], q[12]);
            o.hang_wt = q[13];
            o.along = q[14];
            o.face = q[15];
            return o;
        }

        fragment float4 handFragment(HandOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]],
                                     texture2d<float> t0 [[texture(0)]], texture2d<float> t1 [[texture(1)]],
                                     texture2d<float> t2 [[texture(2)]], texture2d<float> t3 [[texture(3)]]) {
            float2 fp = v.pic * u.full_map.zw + u.full_map.xy;
            float4 hung_s = t1.sample(cs, v.hang_pic);
            float4 t_s = t0.sample(cs, v.pic);
            float4 full = t3.sample(cs, fp);
            float al = u.line.a;
            float on_mask = step(0.0, v.hang_pic.x) * step(v.hang_pic.x, 1.0) * step(0.0, v.hang_pic.y) * step(v.hang_pic.y, 1.0);
            float4 hung = hung_s * on_mask;
            float hang_hand = u.h.z * step(-1.5, v.uv.y) * u.h.w;
            al *= mix(1.0, hung.a, hang_hand * max(u.i.x, smoothstep(0.75, 0.98, u.h.w)));
            float2 in01 = step(float2(0.0), v.pic) * step(v.pic, float2(1.0));
            float in_pic = in01.x * in01.y;
            float differs = t2.sample(cs, v.pic, level(2.0)).a * in_pic;
            float hand2 = t0.sample(cs, v.pic, level(2.0)).a;
            float drawn_here = max(smoothstep(0.03, 0.25, hand2 * in_pic) * smoothstep(0.03, 0.2, differs), smoothstep(0.5, 0.9, differs));
            float2 edge = min(fp, 1.0 - fp);
            float fin = u.i.w * smoothstep(0.0, 0.04, min(edge.x, edge.y));
            float worn = select(1.0, 1.0 - u.lit.w, v.uv.y < -1.5);
            float exact = u.i.y;
            // Skin there, or skin in shadow (off the hand's lit tone the way its shade lies).
            float3 to_shade = u.lit.rgb - u.shade.rgb;
            float3 from_lit = u.lit.rgb - full.rgb;
            float off_skin = length(from_lit - to_shade * max(0.0, dot(from_lit, to_shade) / max(1e-4, dot(to_shade, to_shade))));
            float cut_out = smoothstep(0.35, 0.65, t_s.a * in_pic);
            // Away from where it was drawn (`away.x`: on its way up to it) what the drawing has beside the hand is not what is
            // behind it there: the hand alone, else it brings pieces of the cuff, the hair and the coat along. The wrist wears none
            // of the drawing (`away.y`) while the forearm is still at another angle to the hand than drawn: the drawn one would lie
            // aslant in it. (A bare forearm's too: what its picture has besides skin is mostly the body's clothes at
            // its edges.) (Skin the cut-out misses, a shadow on the palm, stays where the hand is mostly about it, and anything it
            // misses well within: past its edge, pale cloth is skin's colour here and there, and hung on it in shreds.)
            bool wrist = v.uv.y < -1.5;
            float about = t0.sample(cs, v.pic, level(5.0)).a;
            float within = max((1.0 - smoothstep(0.03, 0.06, off_skin)) * smoothstep(0.5, 0.6, about), smoothstep(0.8, 0.92, about));
            float alone = wrist ? 1.0 : mix(1.0, max(cut_out, within), u.away.x);
            float as_drawn = wrist ? 1.0 - u.away.y : 1.0;
            float held = exact * fin * full.a * worn * alone * as_drawn;
            if (v.uv.y >= -1.5) {
                al *= mix(1.0, drawn_here, exact * (1.0 - fin));
            }
            al *= mix(1.0, full.a, exact * fin * worn);
            // Nor what lies beside the drawn hand: a finger found a little off its drawn one would wear the hair or the cloth
            // there. (A finger only: the cut-out misses a palm's shadow. And a bust's: a standing figure's is found well enough,
            // and its cut-out misses more: `wrist.w`, a bust's hand as far as its whole drawing is laid under it.)
            // Skin stays: a palm seen past a curled finger.
            float of_hand = max(cut_out, 1.0 - smoothstep(0.06, 0.12, off_skin));
            al *= mix(1.0, of_hand, exact * fin * u.wrist.w * step(0.001, v.along));
            al *= mix(1.0, alone, exact * fin * worn);
            if (u.solid.a > 0.0) {
                float under = exact * smoothstep(0.85, 0.98, hand2) * t_s.a * in_pic * worn;
                return float4(mix(mix(mix(u.solid.rgb, t_s.rgb, under), full.rgb, held), hung.rgb, hang_hand * hung.a) * al, al);
            }
            float3 n = normalize(v.nrm);
            float d = dot(n, normalize(float3(-0.45, -0.55, 0.7)));
            float3 shade_c = u.shade.rgb;
            float3 lit = mix(u.lit.rgb, shade_c, 0.3);
            float3 shade = mix(shade_c, lit, 0.45);
            float3 toon = mix(shade, lit, smoothstep(-0.3, -0.05, d));
            float on_f = step(0.001, v.along);
            toon = mix(toon, mix(mix(shade_c, lit, 0.15), lit, smoothstep(-0.2, 0.15, d)), on_f);
            float rim = 1.0 - smoothstep(0.3, 0.92, abs(n.z));
            float end_on = smoothstep(0.45, 0.8, v.face);
            toon = mix(toon, shade_c * float3(0.96, 0.86, 0.86) * float3(0.9, 0.79, 0.79), rim * on_f * 0.95 * (1.0 - 0.8 * end_on));
            float4 t = t_s * in_pic;
            float lod = mix(3.0, 1.5, on_f);
            float e = smoothstep(0.4, 0.95, t0.sample(cs, v.pic, level(lod)).a * in_pic);
            float side_on = 1.0 - smoothstep(0.35, 0.75, abs(n.z));
            float ink = 1.0 - smoothstep(0.05, 0.2, dot(t.rgb - shade_c * 0.85, float3(0.3, 0.59, 0.11)));
            float drop = on_f * (0.35 + 0.65 * side_on);
            float w = t.a * e * v.wt * (1.0 - ink * max(drop, 1.0 - u.i.z));
            // Between gestures the drawing only as near as the hand still is to it.
            w *= 1.0 - u.shade.w;
            float inside = smoothstep(0.85, 0.98, hand2);
            w = max(w, exact * max(inside, smoothstep(0.5, 0.95, t.a)) * t.a);
            float hang_level = t1.sample(cs, v.hang_pic, level(3.0)).a;
            if (v.uv.y < -1.5) {
                float side = 1.0 - smoothstep(0.15, 0.7, abs(n.z));
                toon = mix(u.wrist.rgb, mix(shade_c, u.wrist.rgb, 0.45), 1.0 - smoothstep(-0.3, -0.05, d));
                toon = mix(toon, shade_c * float3(0.93, 0.85, 0.84), max(v.uv.x * 0.85, side * 0.32));
                toon = mix(toon, u.wrist.rgb, smoothstep(0.45, 0.8, -2.0 - v.uv.y));
                float4 hh = hung_s;
                float hw = hh.a * smoothstep(0.4, 0.95, hang_level) * v.hang_wt * u.h.y;
                hw *= on_mask;
                float rw = w * (1.0 - u.h.x) * worn * as_drawn;
                w = rw + hw * (1.0 - rw);
                if (w > 0.0) {
                    t = float4((t.rgb * rw + hh.rgb * hw * (1.0 - rw)) / w, t.a);
                }
            } else {
                w = mix(w, 1.0, hang_hand * hung.a);
                t = float4(mix(t.rgb, hung.rgb, hang_hand * hung.a), t.a);
            }
            toon = mix(toon, toon * float3(1.0, 0.86, 0.84), smoothstep(0.72, 0.97, v.along) * 0.75);
            float joint = max(1.0 - smoothstep(0.004, 0.02, abs(v.along - 0.3333)), 0.7 * (1.0 - smoothstep(0.004, 0.018, abs(v.along - 0.6667))));
            toon = mix(toon, shade_c * float3(0.82, 0.68, 0.66), joint * smoothstep(0.45, 0.8, n.z) * step(0.01, v.along) * 0.35);
            return float4(mix(mix(toon, t.rgb, w), full.rgb, held) * al, al);
        }

        // ---- A drawing laid on the arm: t0.

        struct HeldOut {
            float4 at [[position]];
            float2 uv;
        };

        vertex HeldOut heldVertex(uint id [[vertex_id]], const device float *m [[buffer(0)]], constant Arm &u [[buffer(1)]]) {
            const device float *q = m + id * 4;
            HeldOut o;
            o.at = float4(q[0] / u.size.x * 2.0 - 1.0, clip_y(q[1], u), 0.5, 1.0);
            o.uv = float2(q[2], q[3]);
            return o;
        }

        fragment float4 heldFragment(HeldOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]], texture2d<float> t0 [[texture(0)]]) {
            float4 c = t0.sample(cs, v.uv);
            // A mark: only where the picture is that solid.
            if (c.a < u.solid.a) {
                discard_fragment();
                return float4(0.0);
            }
            float a = c.a * u.line.a;
            return float4(c.rgb * a, a);
        }

        // ---- A full-screen triangle.

        struct FullOut { float4 at [[position]]; };

        vertex FullOut fullVertex(uint id [[vertex_id]]) {
            float2 p = float2(float((id << 1u) & 2u), float(id & 2u));
            FullOut o;
            o.at = float4(p * 2.0 - 1.0, 0.5, 1.0);
            return o;
        }

        // ---- The whole drawn hand where it was drawn, carried with the hand: t0 the hand's cut-out, t1 the whole drawn hand.

        fragment float4 wholeFragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]],
                                      texture2d<float> t0 [[texture(0)]], texture2d<float> t1 [[texture(1)]]) {
            // (In the arm's target, its rows up from the bottom: the rows there are less the row is the row down. On her
            // surface as kept (`rows` 1) they count down from the top, from where her canvas starts in it.)
            float2 local = v.at.xy - u.sides.zw;
            float3 p = float3(float2(local.x, u.rows.x > 0.0 ? local.y : u.j.z - local.y) * u.j.xy, 1.0);
            float2 q = float2(dot(u.row0.xyz, p), dot(u.row1.xyz, p));
            float2 uv = (q - u.pic_map.xy) * u.pic_map.zw;
            // Coming on (`i.y`) a bust's (`away.y`) grows down from the palm to the wrist, solid but for its very start: faded in,
            // the cuff showed through its heel.
            float t = dot(q - u.axis.xy, u.axis.zw) / dot(u.axis.zw, u.axis.zw);
            float start = max(0.6 * (1.0 - u.i.y), 0.1 * u.away.x);
            float grown = smoothstep(start - 0.12, start, t) * mix(1.0, u.i.y, smoothstep(0.6, 0.9, t)) * smoothstep(0.0, 0.25, u.i.y);
            float along = mix(smoothstep(-0.12, 0.0, t) * u.i.y, grown, u.away.y);
            float2 fp = uv * u.full_map.zw + u.full_map.xy;
            float2 edge = min(fp, 1.0 - fp);
            float4 c = t1.sample(cs, fp);
            float2 in01 = step(float2(0.0), uv) * step(uv, float2(1.0));
            float a = along * smoothstep(0.0, 0.04, min(edge.x, edge.y)) * smoothstep(0.5, 0.9, t0.sample(cs, uv).a) * c.a * in01.x * in01.y;
            if (u.j.w > 0.0) {
                if (a < 0.5) {
                    discard_fragment();
                    return float4(0.0);
                }
                return float4(1.0);
            }
            return float4(c.rgb * a, a);
        }

        // ---- The gap shadow between fingers and the small holes the hand closes: t0 the arm's own target, t1 what the
        // hand covers.

        float3 gap_fill(float2 uv, constant Arm &u, sampler cs, texture2d<float> t0, texture2d<float> t1) {
            float3 s = float3(0.0);
            float w = 0.0;
            float2 step_ = u.pixel.zw;
            for (int a = 0; a < 16; a++) {
                float th = float(a) * 0.392699;
                float2 dir = float2(cos(th), sin(th));
                for (int i = 1; i <= 28; i++) {
                    float d = u.k.y * float(i) / 28.0;
                    if (t1.sample(cs, uv + dir * d * step_, level(0.0)).a < 0.5) {
                        continue;
                    }
                    float4 c = t0.sample(cs, uv + dir * (d + 3.0) * step_, level(0.0));
                    if (c.a > 0.9) {
                        float3 col = c.rgb / c.a;
                        float3 e = col - u.skin.rgb;
                        float k = exp(-dot(e, e) * 12.0) / d;
                        s += col * k;
                        w += k;
                    }
                    break;
                }
            }
            return select(u.hole_tone.rgb, mix(u.hole_tone.rgb, s / w, 0.85), w > 1e-4);
        }

        fragment float4 gapFragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]],
                                    texture2d<float> t0 [[texture(0)]], texture2d<float> t1 [[texture(1)]]) {
            float2 uv = v.at.xy * u.pixel.xy;
            float2 step_ = u.pixel.zw;
            float sigma = u.k.x;
            float own = t1.sample(cs, uv, level(0.0)).a;
            float s = 0.0;
            float w = 0.0;
            for (int y = -3; y <= 3; y++) {
                for (int x = -3; x <= 3; x++) {
                    float2 d = float2(float(x), float(y)) * sigma * 0.7;
                    float g = exp(-dot(d, d) / (2.0 * sigma * sigma));
                    s += t1.sample(cs, uv + d * step_, level(0.0)).a * g;
                    w += g;
                }
            }
            float k = clamp((s / w - 0.6) / 0.2, 0.0, 1.0) * (1.0 - own) * 0.85;
            bool wide = own < 0.5;
            for (int y = -3; y <= 3 && wide; y++) {
                for (int x = -3; x <= 3 && wide; x++) {
                    if (x * x + y * y <= 10) {
                        wide = t1.sample(cs, uv + float2(float(x), float(y)) * step_, level(0.0)).a < 0.5;
                    }
                }
            }
            if (own < 0.5) {
                int open = 0;
                for (int a = 0; a < 16 && open <= 6 && (open == 0 || !wide); a++) {
                    float th = float(a) * 0.392699;
                    float2 dir = float2(cos(th), sin(th));
                    bool hit = false;
                    for (int i = 1; i <= 14 && !hit; i++) {
                        hit = t1.sample(cs, uv + dir * u.k.y * float(i) / 14.0 * step_, level(0.0)).a > 0.5;
                    }
                    if (!hit) {
                        open++;
                    }
                }
                if (open == 0 && wide) {
                    float3 c = gap_fill(uv, u, cs, t0, t1);
                    return float4(c.r, 1.0, c.g, c.b);
                }
                if (open <= 6 && !wide) {
                    return float4(k, 0.4, own, 1.0);
                }
            }
            return float4(k, 0.0, own, 1.0);
        }

        // ---- Laid over the arm: the gap's shadow, a hole's skin: t0 the gap mask.

        int cores_at(float2 c, constant Arm &u, sampler cs, texture2d<float> t0) {
            int n = 0;
            for (int y = -9; y <= 9; y++) {
                for (int x = -9; x <= 9; x++) {
                    if (x * x + y * y <= 81 && t0.sample(cs, c + float2(float(x), float(y)) * u.pixel.zw, level(0.0)).g > 0.7) {
                        n++;
                    }
                }
            }
            return n;
        }

        fragment float4 gap2Fragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], texture2d<float> t0 [[texture(0)]]) {
            // The mask's own texel (the web's is read NEAREST): a hole's colour lies where a gap's marks do beside it, and
            // read between the two would be neither.
            constexpr sampler cs(filter::nearest, address::clamp_to_edge);
            const int min_core = 18;
            float2 uv = v.at.xy * u.pixel.xy;
            float2 step_ = u.pixel.zw;
            float4 m = t0.sample(cs, uv, level(0.0));
            int best = 99;
            float3 col = u.hole_tone.rgb;
            float2 at0 = float2(0.0);
            for (int y = -6; y <= 6; y++) {
                for (int x = -6; x <= 6; x++) {
                    int r = x * x + y * y;
                    if (r > 36 || r >= best) {
                        continue;
                    }
                    float4 n = t0.sample(cs, uv + float2(float(x), float(y)) * step_, level(0.0));
                    if (n.g > 0.7) {
                        best = r;
                        col = float3(n.r, n.b, n.a);
                        at0 = float2(float(x), float(y)) * step_;
                    }
                }
            }
            if (best < 99 && cores_at(uv + at0, u, cs, t0) < min_core && cores_at(uv, u, cs, t0) < min_core) {
                if (m.g > 0.7) {
                    return float4(u.tone.rgb * 0.85, 0.85);
                }
                best = 99;
            }
            if (m.g > 0.7) {
                return float4(m.r, m.b, m.a, 1.0);
            }
            if (best <= 10 && m.b < 0.5) {
                return float4(col, 1.0);
            }
            if (best < 99 && m.b < 0.5) {
                bool clear = true;
                for (int t = 1; t < 6 && clear; t++) {
                    clear = t0.sample(cs, uv + at0 * float(t) / 6.0, level(0.0)).b < 0.5;
                }
                if (clear) {
                    return float4(col, 1.0);
                }
            }
            if (best < 99 && m.b >= 0.5) {
                float a = mix(1.0, 0.6, clamp(float(best - 25) / 11.0, 0.0, 1.0));
                return float4(col * a, a);
            }
            if (m.g > 0.2) {
                float2 near = float2(0.0);
                for (int y = -8; y <= 8; y++) {
                    for (int x = -8; x <= 8; x++) {
                        int r = x * x + y * y;
                        if (r > 64) {
                            continue;
                        }
                        float2 d = float2(float(x), float(y)) * step_;
                        float4 n = t0.sample(cs, uv + d, level(0.0));
                        if (n.g < 0.7) {
                            continue;
                        }
                        bool clear = true;
                        for (int t = 1; t < 8 && clear; t++) {
                            clear = t0.sample(cs, uv + d * float(t) / 8.0, level(0.0)).b < 0.5;
                        }
                        if (clear && r < best) {
                            best = r;
                            col = float3(n.r, n.b, n.a);
                            near = d;
                        }
                    }
                }
                if (best < 99 && (cores_at(uv + near, u, cs, t0) >= min_core || cores_at(uv, u, cs, t0) >= min_core)) {
                    return float4(col, 1.0);
                }
            }
            return float4(u.tone.rgb * m.r, m.r);
        }

        // ---- The arm's target laid on her: t0 the arm, nothing below the picture's foot nor past its cut sides.
        // `origin` is where her canvas starts in the frame drawn into.

        // The arm's target where it lies on her (before its presence); false where it is cut away (below the picture's
        // foot, past its cut sides).
        // (The arm's target's rows count up from the bottom; her canvas's too (`rows` −1), as the web's composite reads
        // `gl_FragCoord`; her surface's as kept down from the top.)
        bool laid(float4 at, constant Arm &u, sampler cs, texture2d<float> t0, thread float4 &out) {
            float2 local = at.xy - u.sides.zw;
            float2 uv = float2(local.x * u.pixel.x, 1.0 - local.y * u.pixel.y);
            float2 p = local * u.j.xy;
            if (u.rows.x < 0.0) {
                uv = local * u.pixel.xy;
                p = float2(local.x, 1.0 / u.pixel.y - local.y) * u.j.xy;
            }
            int feet = int(u.k.z);
            if (feet >= 2) {
                float foot = u.foot[0].y;
                for (int i = 1; i < 16; i++) {
                    if (i >= feet) {
                        break;
                    }
                    float4 a4 = u.foot[(i - 1) / 2];
                    float4 b4 = u.foot[i / 2];
                    float2 a = select(a4.xy, a4.zw, ((i - 1) % 2) == 1);
                    float2 b = select(b4.xy, b4.zw, (i % 2) == 1);
                    if (p.x >= a.x) {
                        foot = select(b.y, mix(a.y, b.y, (p.x - a.x) / max(1e-4, b.x - a.x)), p.x <= b.x);
                    }
                }
                if (p.y > foot) {
                    return false;
                }
            }
            if (p.x < u.sides.x - u.j.x || p.x > u.sides.y + u.j.x) {
                return false;
            }
            out = t0.sample(cs, uv, level(0.0));
            return true;
        }

        // Lifted for glasses that add light to the room, as her layers are.
        float4 glowed(float4 c, float amount) {
            if (amount <= 0.0 || c.a <= 0.0) {
                return c;
            }
            float3 straight = clamp(c.rgb / c.a, float3(0.0), float3(1.0));
            float3 lift = 1.0 - straight;
            float3 lifted = straight + 0.3 * amount * lift * lift * lift;
            return float4(lifted * c.a, c.a);
        }

        fragment float4 compositeFragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]], texture2d<float> t0 [[texture(0)]]) {
            float4 c;
            if (!laid(v.at, u, cs, t0, c)) {
                discard_fragment();
                return float4(0.0);
            }
            return glowed(c, u.k.w) * u.line.a;
        }

        // On her surface for the light: not its colours but flat, at an arm's height (`FIGURE_ARM_HEIGHT`) or a hand's
        // (`FIGURE_HAND_HEIGHT`).
        fragment float4 surfaceArmFragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]], texture2d<float> t0 [[texture(0)]]) {
            float4 c;
            if (!laid(v.at, u, cs, t0, c)) {
                discard_fragment();
                return float4(0.0);
            }
            return float4(float2(128.0 / 255.0), 0.9, 1.0) * (c.a * u.line.a);
        }

        fragment float4 surfaceHandFragment(FullOut v [[stage_in]], constant Arm &u [[buffer(0)]], sampler cs [[sampler(1)]], texture2d<float> t0 [[texture(0)]]) {
            float4 c;
            if (!laid(v.at, u, cs, t0, c)) {
                discard_fragment();
                return float4(0.0);
            }
            return float4(float2(128.0 / 255.0), 1.0, 1.0) * (c.a * u.line.a);
        }
        """
    }
}
