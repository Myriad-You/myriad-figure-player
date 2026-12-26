import Foundation

/// webglRuntime.ts vertex/fragment effects in Metal Shading Language; premultiplied throughout.
///
/// `rows` (the scene's `canvas.z`, the sticker's `view.w`, the fragment's `sampling.z`) is 1 drawn the right way up, −1
/// drawn into her four-sample canvas upside down, its rows up from the bottom as ANGLE lays the web's GL framebuffers in
/// Metal's memory (`RigSceneRenderer.samples`); the eye mask, drawn the right way up, is then read with its rows turned.
enum RigMetalShaders {
    public static let source = """
    #include <metal_stdlib>
    using namespace metal;
    struct Vertex { float4 position [[position]]; float2 uv; };
    struct StickerUniforms { float4 box, view, ink; };
    vertex Vertex stickerVertex(uint id [[vertex_id]], constant StickerUniforms &u [[buffer(0)]]) {
        constexpr float2 corners[] = {float2(-1,-1),float2(1,-1),float2(1,1),float2(-1,-1),float2(1,1),float2(-1,1)};
        float2 p = corners[id], pos = u.box.xy + p * u.box.z;
        return {float4(pos.x / u.view.x * 2 - 1, (1 - pos.y / u.view.y * 2) * u.view.w, 0, 1), p};
    }
    fragment float4 stickerFragment(Vertex in [[stage_in]], constant StickerUniforms &u [[buffer(0)]]) {
        float r = length(in.uv), aa = max(fwidth(r), 0.01f);
        float ring = (1-smoothstep(0.90f-aa,0.90f+aa,r))*smoothstep(0.39f-aa,0.39f+aa,r);
        float paper = (1-smoothstep(0.86f-aa,0.86f+aa,r))*smoothstep(0.43f-aa,0.43f+aa,r);
        float inner = (1-smoothstep(0.76f-aa,0.76f+aa,r))*smoothstep(0.53f-aa,0.53f+aa,r);
        float sweep = fract((atan2(in.uv.y,in.uv.x)-u.view.z)/6.2831853f);
        float a = ring * u.box.w;
        float3 tint = mix(u.ink.xyz,float3(1),paper);
        tint = mix(tint,u.ink.xyz,inner*(0.2f+0.8f*sweep));
        return float4(tint*a,a);
    }
    // bustFade.ts: over the finished figure, what is drawn times how much of it shows there; below her lower edge
    // (edge.x, in target pixels; edge.y the fade's height) is not hers.
    vertex float4 bustFadeVertex(uint id [[vertex_id]]) { return float4(id == 1 ? 3.0f : -1.0f, id == 2 ? 3.0f : -1.0f, 0, 1); }
    // Her canvas as resolved, upside down, written the right way up (over bustFadeVertex's triangle, every pixel).
    fragment float4 turnBackFragment(float4 at [[position]], texture2d<float, access::read> canvas [[texture(0)]]) {
        return canvas.read(uint2(uint(at.x), canvas.get_height() - 1 - uint(at.y)));
    }
    fragment float4 bustFadeFragment(float4 at [[position]], constant float2 &edge [[buffer(0)]]) {
        float shown = smoothstep(0.0f, 1.0f, (edge.x - at.y) / edge.y);
        if (shown >= 1.0f || at.y > edge.x) discard_fragment();
        return float4(0, 0, 0, shown);
    }
    struct VertexUniforms { float4 c0, c1, c2, canvas, body, lift, pitch; };
    struct FragmentUniforms { float4 effects, atlas, neck, crown, own, multiply, sampling; float2 bands[16]; };
    float2 finalBodyPosture(float2 p, float4 f, float3 pose) {
        if (pose.y != 0 || pose.z != 0) {
            float span = max(1.0f, f.z - pose.x), t = clamp((f.z - p.y) / span, 0.0f, 1.0f);
            float share = t * t * (3 - 2 * t);
            float correction = p.y < pose.x ? (p.y - pose.x) * pose.y : pose.y * span * t * t * (1 - t);
            p = float2(f.x + (p.x - f.x) * (1 + pose.y * share), p.y + pose.z * share + correction);
        }
        float span = max(1.0f, f.z - f.y), t = clamp((f.z - p.y) / span, 0.0f, 1.0f);
        float amount = clamp(f.w, -span * 0.08f, span * 0.08f), gradient = amount * 6 * t * (1 - t) / span;
        float away = clamp((abs(p.x - f.x) / span - 0.5f) / 0.5f, 0.0f, 1.0f);
        float widened = (1 / sqrt(1 + gradient) - 1) * (1 - away * away * (3 - 2 * away));
        return float2(f.x + (p.x - f.x) * (1 + widened), p.y - amount * t * t * (3 - 2 * t));
    }
    vertex Vertex sceneVertex(uint id [[vertex_id]], const device float4 *points [[buffer(0)]], constant VertexUniforms &u [[buffer(1)]]) {
        float4 p = points[id];
        float2 layer = u.c0.xy * p.x + u.c1.xy * p.y + u.c2.xy;
        float2 offset = layer - u.body.xy;
        float share = u.body.w > 0 ? smoothstep(0.0f, 1.0f, -offset.y / u.body.w) : 1;
        float angle = u.body.z * share, c = cos(angle), s = sin(angle);
        float2 transformed = u.body.xy + float2(offset.x * c - offset.y * s, offset.x * s + offset.y * c);
        transformed = finalBodyPosture(transformed, u.lift, u.pitch.xyz);
        return {float4(transformed.x / u.canvas.x * 2 - 1, (1 - transformed.y / u.canvas.y * 2) * u.canvas.z, 0, 1), p.zw};
    }
    // Catmull-Rom in 9 bilinear taps of level `at` (atlasSampling.ts CATMULL_ROM_GLSL, CATMULL_ROM_LEVELS_GLSL): the 16 texels of the 4×4 kernel,
    // the middle pairs merged by where their weights put them; clamped back to premultiplied colour, as it overshoots.
    float4 catmullRom(texture2d<float> t, sampler s, float2 uv, float at) {
      float2 size = float2(t.get_width(uint(at)), t.get_height(uint(at)));
      float2 samplePos = uv * size;
      float2 texPos1 = floor(samplePos - 0.5) + 0.5;
      float2 f = samplePos - texPos1;
      float2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
      float2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
      float2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
      float2 w3 = f * f * (-0.5 + 0.5 * f);
      float2 w12 = w1 + w2;
      float2 offset12 = w2 / w12;
      float2 p0 = (texPos1 - 1.0) / size, p3 = (texPos1 + 2.0) / size, p12 = (texPos1 + offset12) / size;
      float4 r = float4(0.0);
      r += t.sample(s, float2(p0.x, p0.y), level(at)) * w0.x * w0.y;
      r += t.sample(s, float2(p12.x, p0.y), level(at)) * w12.x * w0.y;
      r += t.sample(s, float2(p3.x, p0.y), level(at)) * w3.x * w0.y;
      r += t.sample(s, float2(p0.x, p12.y), level(at)) * w0.x * w12.y;
      r += t.sample(s, float2(p12.x, p12.y), level(at)) * w12.x * w12.y;
      r += t.sample(s, float2(p3.x, p12.y), level(at)) * w3.x * w12.y;
      r += t.sample(s, float2(p0.x, p3.y), level(at)) * w0.x * w3.y;
      r += t.sample(s, float2(p12.x, p3.y), level(at)) * w12.x * w3.y;
      r += t.sample(s, float2(p3.x, p3.y), level(at)) * w3.x * w3.y;
      r.a = clamp(r.a, 0.0, 1.0);
      r.rgb = clamp(r.rgb, float3(0.0), float3(r.a));
      return r;
    }
    // A read of the atlas (or a picture of its own) as u.sampling has it (atlasSample): the way, a LOD bias, `rows`, and
    // the level Catmull-Rom reads at, or a mix of the two between 0 and 1.
    float4 atlasSample(texture2d<float> t, sampler s, float2 uv, constant FragmentUniforms &u) {
      if (u.sampling.x == 1.0) {
        float at = u.sampling.w;
        if (at <= 0.0 || at >= 1.0) return catmullRom(t, s, uv, at);
        return mix(catmullRom(t, s, uv, 0.0), catmullRom(t, s, uv, 1.0), at);
      }
      if (u.sampling.x == 2.0) return t.sample(s, uv, bias(u.sampling.y));
      return t.sample(s, uv);
    }
    float2 atlas_uv(float2 local_uv, constant FragmentUniforms &u) {
      return u.atlas.xy + local_uv * u.atlas.zw;
    }

    float tear_water_mask(float4 color, float y) {
      float3 straight = color.rgb / max(color.a, 0.001);
      float blue_water = smoothstep(0.06, 0.18, straight.b - straight.r)
        * smoothstep(0.04, 0.16, straight.g - straight.r);
      float pale_highlight = smoothstep(0.72, 0.94, max(straight.r, straight.g))
        * smoothstep(-0.02, 0.08, straight.b - straight.r);
      return max(blue_water, pale_highlight)
        * smoothstep(0.25, 0.33, y)
        * smoothstep(0.01, 0.12, color.a);
    }

    float tear_center(float y, float side) {
      if (side < 0.0) {
        if (y < 0.39) return mix(0.23, 0.27, clamp((y - 0.29) / 0.10, 0.0, 1.0));
        if (y < 0.52) return mix(0.27, 0.24, (y - 0.39) / 0.13);
        if (y < 0.70) return mix(0.24, 0.30, (y - 0.52) / 0.18);
        if (y < 0.89) return mix(0.30, 0.27, (y - 0.70) / 0.19);
        return 0.27;
      }
      if (y < 0.40) return mix(0.77, 0.73, clamp((y - 0.30) / 0.10, 0.0, 1.0));
      if (y < 0.53) return mix(0.73, 0.76, (y - 0.40) / 0.13);
      if (y < 0.71) return mix(0.76, 0.70, (y - 0.53) / 0.18);
      if (y < 0.90) return mix(0.70, 0.73, (y - 0.71) / 0.19);
      return 0.73;
    }

    fragment float4 sceneFragment(Vertex v [[stage_in]], texture2d<float> atlas [[texture(0)]], texture2d<float, access::read> mask [[texture(1)]], sampler s [[sampler(0)]], constant FragmentUniforms &u [[buffer(0)]]) {

      float2 local_uv = (v.uv - u.atlas.xy) / u.atlas.zw;
      float4 color = atlasSample(atlas, s, u.own.z > 0.0 ? u.own.xy + local_uv * u.own.zw : v.uv, u);
      float cry_amount = abs(u.effects.w);
      if (cry_amount > 0.001) {
        float side = u.effects.w < 0.0 ? -1.0 : 1.0;
        float root_y = side < 0.0 ? 0.29 : 0.30;
        float source_span = 0.70;
        float side_phase = side < 0.0 ? 0.0 : 0.055;
        float cycle = fract(u.effects.z * 0.62 + side_phase);
        float grow = smoothstep(0.02, 0.29, cycle)
          * (1.0 - smoothstep(0.34, 0.52, cycle));
        float recoil = smoothstep(0.34, 0.58, cycle)
          * (1.0 - smoothstep(0.78, 0.98, cycle));
        float stretch = 0.775 + grow * 0.075 - recoil * 0.035;
        float source_y = root_y + (local_uv.y - root_y) / stretch;
        float stream_progress = clamp(
          (local_uv.y - root_y) / (source_span * stretch),
          0.0,
          1.0
        );
        float tip_weight = smoothstep(0.62, 0.98, stream_progress);
        float width_scale = 1.0 + tip_weight * (0.07 + grow * 0.13);
        float source_center = tear_center(source_y, side);
        float source_x = source_center + (local_uv.x - source_center) / width_scale;
        float4 attached_sample = atlasSample(atlas, s, atlas_uv(float2(source_x, source_y), u), u);
        float base_water = tear_water_mask(color, local_uv.y);
        float attached_water = tear_water_mask(attached_sample, source_y)
          * step(root_y, local_uv.y)
          * step(local_uv.y, root_y + source_span * stretch);

        float drop_progress = clamp((cycle - 0.27) / 0.62, 0.0, 1.0);
        float drop_visible = smoothstep(0.25, 0.34, cycle)
          * (1.0 - smoothstep(0.84, 0.98, cycle));
        float drop_source_y = side < 0.0 ? 0.89 : 0.90;
        float drop_source_x = tear_center(drop_source_y, side);
        float drop_center_x = drop_source_x
          + side * drop_progress * 0.012
          + sin(drop_progress * 3.14159265) * side * 0.004;
        float drop_center_y = 0.83
          + drop_progress * 0.10
          + drop_progress * drop_progress * 0.035;
        float drop_radius_x = mix(0.042, 0.031, drop_progress);
        float drop_radius_y = mix(0.052, 0.039, drop_progress);
        float2 drop_source_uv = float2(
          drop_source_x + (local_uv.x - drop_center_x) * (0.068 / drop_radius_x),
          drop_source_y + (local_uv.y - drop_center_y) * (0.072 / drop_radius_y)
        );
        float4 drop_sample = atlasSample(atlas, s, atlas_uv(drop_source_uv, u), u);
        float drop_water = tear_water_mask(drop_sample, drop_source_uv.y)
          * step(0.805, drop_source_uv.y)
          * step(drop_source_uv.y, 0.955)
          * drop_visible;

        float4 dry_eye = color * (1.0 - base_water);
        float4 attached_tear = attached_sample * attached_water;
        float4 falling_drop = drop_sample * drop_water;
        float4 moving_water = attached_tear
          + falling_drop * (1.0 - attached_tear.a);
        color = dry_eye + moving_water * (1.0 - dry_eye.a);
      }
      if (u.crown.w > 0.5) {
        return float4(color.a);
      }
      if (color.a < u.effects.y) discard_fragment();
      float neck_opacity = 1.0;
      if (u.neck.xy.y > u.neck.xy.x) {
        float2 band = u.neck.xy;
        if (u.neck.zw.y > u.neck.zw.x) {
          float column = clamp((local_uv.x - u.neck.zw.x)
            / (u.neck.zw.y - u.neck.zw.x), 0.0, 1.0)
            * 15.0;
          int left = min(int(floor(column)), 14);
          band = mix(u.bands[left], u.bands[left + 1], column - float(left));
        }
        neck_opacity -= smoothstep(band.x, band.y, local_uv.y);
      }
      float crown_opacity = u.crown.xy.y > u.crown.xy.x
        ? 1.0 - smoothstep(u.crown.xy.x, u.crown.xy.y, local_uv.y) : 1.0;
      // 3: a brow drawn over the hair, kept to the face's skin (the mask's blue).
      uint2 masked = uint2(v.position.xy);
      if (u.sampling.z < 0.0) masked.y = mask.get_height() - 1 - masked.y;
      float4 masks = mask.read(masked);
      float eye_mask = u.crown.z == 0 ? 1.0 : (u.crown.z == 1 ? masks.r : (u.crown.z == 2 ? masks.g : masks.b));
      float4 out_color = color * (u.effects.x * neck_opacity * crown_opacity * eye_mask);
      out_color.rgb *= u.multiply.rgb;
      return out_color;
    }
    """
}
