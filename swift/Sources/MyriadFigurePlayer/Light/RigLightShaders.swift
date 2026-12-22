import Foundation

/// Her light over a frame already drawn (docs/light.md §4–5, lightPass.ts) in Metal Shading Language: `lit` is
/// figureLightPixel (RigFigureLight.pixel), `lightFragment` gathers what it reads from the frame's copy and her surface,
/// `levelFragment` makes the copy's mip levels. The canvas here is y down, as the frame and her light atlas are.
enum RigLightShaders {
    static let source = """
    #include <metal_stdlib>
    using namespace metal;

    struct LightUniforms {
        float4 size, toward, key, keyColor, keyShadowColor, keyReach, shadow, style, hair, hairColor;
        float4 rim, rimColor, glow, glowColor, grade, atmosphere, atmosphereColor, atmosphereAccent;
        float4 bokeh[6]; float4 bokehHue[2]; float4 dust[24]; float4 dustHue[6];
    };

    struct Read {
        float4 figure; float2 place, slope; bool hasSurface;
        float2 normal; float height; float ahead[12], aheadMost[12]; float2 hairAhead, hairAheadMost; float about;
        float toward, near, far, wide; float4 behind;
    };

    struct FullVertex { float4 position [[position]]; };

    vertex FullVertex fullVertex(uint id [[vertex_id]]) {
        return {float4(id == 1 ? 3.0f : -1.0f, id == 2 ? -3.0f : 1.0f, 0, 1)};
    }

    static float hairAt(float h, float most) {
        // Up to hair's height and no further: what stands above it (a modelled arm) is no hair, nor is its blurred edge.
        return smoothstep(0.72f, 0.86f, h) * (1.0f - smoothstep(0.885f, 0.9f, most));
    }

    // figureLightPixel.
    static float4 lit(thread const Read &r, constant LightUniforms &u) {
        float4 figure = r.figure;
        float3 straight = figure.a > 0 ? figure.rgb / figure.a : float3(0);
        if (u.grade.w > 0) {
            const float3 luma = float3(0.2126f, 0.7152f, 0.0722f);
            float before = dot(straight, luma);
            float3 tinted = straight * u.grade.rgb;
            float after = dot(tinted, luma);
            tinted = min(float3(1), tinted * (after > 1e-4f ? before / after : 1.0f));
            straight += (tinted - straight) * u.grade.w;
        }
        if (u.key.x > 0 || u.key.y > 0) {
            float2 toward = u.toward.xy;
            float across = clamp(dot(r.place - 0.5f, toward) * u.key.z, -1.0f, 1.0f);
            float facing = clamp(-dot(r.slope, toward) * 1.5f, -1.0f, 1.0f);
            float t = clamp(across + facing * u.key.w, -1.0f, 1.0f);
            float castShade = 0, hairShade = 0;
            if (r.hasSurface) {
                float3 n = normalize(float3(r.normal, sqrt(max(0.0f, 1.0f - dot(r.normal, r.normal))) + 0.05f));
                float3 l = normalize(float3(toward, u.shadow.w));
                float form = clamp((dot(n, l) - l.z) * 1.8f, -1.0f, 1.0f);
                float skin = 1.0f - smoothstep(0.66f, 0.72f, r.height);
                float shade = 0;
                for (int i = 1; i <= 12; i++) {
                    float f = float(i) / 12.0f, hq = r.ahead[i - 1];
                    shade = max(shade, smoothstep(0.03f, 0.09f, hq - r.height - u.shadow.z * f) * (1.0f - 0.6f * f) * (1.0f - skin * smoothstep(0.58f, 0.64f, r.aheadMost[i - 1])));
                }
                if (u.hair.x > 0) hairShade = 0.5f * (hairAt(r.hairAhead.x, r.hairAheadMost.x) + hairAt(r.hairAhead.y, r.hairAheadMost.y)) * skin * u.hair.x;
                float clear = smoothstep(0.905f, 0.915f, r.height) * smoothstep(0.93f, 0.96f, r.about);
                t = clamp(across * u.style.z * (1.0f - clear) + form * u.key.w * u.style.x, -1.0f, 1.0f);
                castShade = shade * u.shadow.x;
            }
            float band = smoothstep(0.18f, 0.3f, t) - smoothstep(0.18f, 0.3f, -t);
            t = mix(t, band * 0.8f, u.style.y);
            t = mix(t, min(t, -0.8f), castShade);
            float3 lit = straight * (1.0f + u.keyColor.rgb * u.key.x * max(t, 0.0f) - (1.0f - u.keyShadowColor.rgb) * u.key.y * max(-t, 0.0f));
            float3 rolled = mix(lit, 0.75f + 0.25f * (1.0f - exp(-(lit - 0.75f) / 0.25f)), step(float3(0.75f), lit));
            straight = mix(lit, max(straight, rolled), step(straight, lit));
            straight *= mix(float3(1), u.hairColor.rgb, hairShade);
        }
        if (u.rim.x > 0) {
            float facing = 1.0f - r.toward, around = clamp(2.0f * (1.0f - r.near), 0.0f, 1.0f);
            float rim = u.rim.x * (facing + (around - facing) * u.rim.z);
            straight = 1.0f - (1.0f - straight) * (1.0f - u.rimColor.rgb * rim);
        }
        float glow = u.glow.x * r.far * (1.0f - figure.a);
        // The atmosphere keeps its distance from the outline.
        float under = (1.0f - glow) * (1.0f - min(1.0f, 2.0f * r.wide));
        float3 around = u.glowColor.rgb * glow + r.behind.rgb * under;
        return float4(straight * figure.a + around * (1.0f - figure.a), figure.a + (glow + r.behind.a * under) * (1.0f - figure.a));
    }

    static float4 over(float4 back, float hue, float a, constant LightUniforms &u) {
        float3 c = mix(u.atmosphereColor.rgb, u.atmosphereAccent.rgb, hue);
        return float4(c * a + back.rgb * (1.0f - a), a + back.a * (1.0f - a));
    }

    // figureAtmosphereBehind, at a point in buffer pixels.
    static float4 behind(float2 p, constant LightUniforms &u) {
        float4 back = float4(0);
        if (u.atmosphere.x > 0) {
            for (int i = 0; i < 6; i++) {
                float4 s = u.bokeh[i];
                float d = length(p - s.xy) / s.z;
                back = over(back, u.bokehHue[i / 4][i % 4], s.w * u.atmosphere.x * 0.7f * (1.0f - smoothstep(0.35f, 1.0f, d)) * (0.85f + 0.15f * smoothstep(0.55f, 0.95f, d)), u);
            }
        }
        if (u.atmosphere.y > 0) {
            for (int i = 0; i < 24; i++) {
                float4 s = u.dust[i];
                back = over(back, u.dustHue[i / 4][i % 4], s.w * u.atmosphere.y * (1.0f - smoothstep(0.0f, 1.0f, length(p - s.xy) / s.z)), u);
            }
        }
        return back;
    }

    // Coverage blurred over about a texel of mip level `lod`: four taps of it, half a texel out each way.
    static float coverage(texture2d<float> frame, sampler s, float2 at, float lod, constant LightUniforms &u) {
        float2 d = exp2(lod) * 0.5f / u.size.xy;
        return 0.25f * (frame.sample(s, at + float2(d.x, d.y), level(lod)).a + frame.sample(s, at + float2(-d.x, d.y), level(lod)).a
            + frame.sample(s, at + float2(d.x, -d.y), level(lod)).a + frame.sample(s, at + float2(-d.x, -d.y), level(lod)).a);
    }

    // A height of her surface as filtered: its premultiplied blue over its alpha, 0 where there is next to none.
    static float heightAt(float4 q) { return q.a > 0.02f ? q.b / q.a : 0.0f; }

    // The height at a point as an arm may have it: where the surface is flat, as an arm is laid on it. A lock of hair drawn
    // larger than its atlas has it (Catmull-Rom) reads as high at its edge, but is rounded there; nearly clear, any may.
    static float armAt(float4 q) {
        return q.a > 0.5f && all(abs(q.rg / q.a - 0.5f) < float2(0.01f)) ? q.b / q.a : 0.0f;
    }

    fragment float4 lightFragment(FullVertex in [[stage_in]], constant LightUniforms &u [[buffer(0)]],
                                  texture2d<float> frame [[texture(0)]], texture2d<float> surface [[texture(1)]]) {
        constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_edge);
        float2 at = in.position.xy, uv = at / u.size.xy, toward = u.toward.xy;
        Read r = {};
        r.figure = frame.read(uint2(at), 0);
        r.place = uv;
        if (u.key.x > 0 || u.key.y > 0) {
            float2 o = u.keyReach.x / u.size.xy;
            float lod = u.keyReach.y;
            r.slope = float2(frame.sample(s, uv + float2(o.x, 0), level(lod)).a - frame.sample(s, uv - float2(o.x, 0), level(lod)).a,
                             frame.sample(s, uv + float2(0, o.y), level(lod)).a - frame.sample(s, uv - float2(0, o.y), level(lod)).a);
            if (u.shadow.x > 0) {
                float4 q = surface.read(uint2(at), 0);
                if (q.a > 0.02f) {
                    r.hasSurface = true;
                    r.normal = (q.rg / q.a) * 2.0f - 1.0f;
                    float h0 = q.b / q.a;
                    r.height = h0;
                    float skin = 1.0f - smoothstep(0.66f, 0.72f, h0);
                    for (int i = 1; i <= 12; i++) {
                        float f = float(i) / 12.0f;
                        // On skin the heights are read unblurred: blurred, hair's height mixed with the skin's passes for a collar's.
                        float2 there = uv + toward * (u.shadow.y * f) / u.size.xy;
                        float hq = heightAt(surface.sample(s, there, level((0.5f + 2.5f * f) * (1.0f - skin)))), most = hq;
                        if (skin > 0 && hq - h0 - u.shadow.z * f > 0.03f) {
                            // Hair's soft edge over a garment reads as some height between the two, a collar's: what is about it tells.
                            float2 o = float2(max(1.0f, u.size.y / 1000.0f)) / u.size.xy;
                            for (int k = 0; k < 8; k++) {
                                float back = k % 2 == 0 ? 1.0f : -1.0f;
                                float2 way = k < 4 ? float2(k < 2 ? 1.0f : -1.0f, back) : float2(k < 6 ? 2.5f : 0.0f, k < 6 ? 0.0f : 2.5f) * back;
                                most = max(most, heightAt(surface.sample(s, there + o * way, level(0.0f))));
                            }
                        }
                        r.ahead[i - 1] = hq; r.aheadMost[i - 1] = most;
                    }
                    if (u.hair.x > 0) {
                        float2 moved = toward * u.hair.y / u.size.xy;
                        for (int j = 0; j < 2; j++) {
                            float2 there = uv + moved * (j == 0 ? 0.5f : 1.0f);
                            float height = heightAt(surface.sample(s, there, level(2.5f))), most = height;
                            if (height > 0.72f) {
                                // A modelled arm's blurred edge goes down through hair's height: what is about it tells it from hair.
                                most = max(most, armAt(surface.sample(s, there, level(0.0f))));
                                for (int k = 0; k < 4; k++) {
                                    float2 way = 2.0f * float2(k < 2 ? 1.0f : -1.0f, k % 2 == 0 ? 1.0f : -1.0f);
                                    most = max(most, armAt(surface.sample(s, there + way / u.size.xy, level(0.0f))));
                                }
                            }
                            r.hairAhead[j] = height; r.hairAheadMost[j] = most;
                        }
                    }
                    r.about = h0;
                    // The edge of one layer over another can read as high, a pixel or two wide.
                    if (smoothstep(0.905f, 0.915f, h0) > 0) r.about = heightAt(surface.sample(s, uv, level(3.0f)));
                }
            }
        }
        if (u.rim.x > 0) {
            r.toward = coverage(frame, s, uv + toward * u.rim.y / u.size.xy, u.rim.w, u);
            r.near = coverage(frame, s, uv, u.rim.w, u);
        }
        if (u.glow.x > 0) r.far = coverage(frame, s, uv, u.glow.z, u);
        if (u.atmosphere.x > 0 || u.atmosphere.y > 0) {
            r.behind = behind(at, u);
            r.wide = frame.sample(s, uv, level(6.0f)).a;
        }
        return lit(r, u);
    }

    // Each texel the level above sampled bilinearly at its centre: a 2×2 mean where the level above is even, a little
    // of a third row or column where it is odd. As the reference player's generateMipmap makes its levels where it was
    // measured (ANGLE on Metal); other implementations of it may filter otherwise.
    fragment float4 levelFragment(FullVertex in [[stage_in]], texture2d<float> above [[texture(0)]]) {
        constexpr sampler s(filter::linear, address::clamp_to_edge);
        float2 here = max(float2(1), floor(float2(above.get_width(), above.get_height()) / 2.0f));
        return above.sample(s, in.position.xy / here, level(0));
    }

    // The conformance cases: each one's Read packed as floats (figure, place and slope, ground, more, normal and hair,
    // ahead in three, its most in three, behind, hair's most: thirteen float4s), each with its own uniforms.
    kernel void lightConformance(device const float4 *reads [[buffer(0)]], constant LightUniforms *us [[buffer(1)]],
                                 device float4 *out [[buffer(2)]], uint id [[thread_position_in_grid]]) {
        device const float4 *p = reads + id * 13;
        Read r = {};
        r.figure = p[0]; r.place = p[1].xy; r.slope = p[1].zw;
        r.hasSurface = p[2].x > 0.5f; r.height = p[2].y; r.about = p[2].z; r.toward = p[2].w;
        r.near = p[3].x; r.far = p[3].y; r.wide = p[3].z;
        r.normal = p[4].xy; r.hairAhead = p[4].zw;
        for (int i = 0; i < 12; i++) {
            r.ahead[i] = p[5 + i / 4][i % 4]; r.aheadMost[i] = p[8 + i / 4][i % 4];
        }
        r.behind = p[11]; r.hairAheadMost = p[12].xy;
        out[id] = lit(r, us[id]);
    }
    """
}
