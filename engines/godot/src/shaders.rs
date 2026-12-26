//! The two canvas shaders the figure is drawn with: `rig.wgsl`'s fragment stage (rust/src/render/rig.wgsl), for what
//! `FigureCore` hands over. The vertex stage's body transform is already in the positions.

/// A layer's triangles: the atlas (premultiplied, gamma space) times the draw's colour multiple (the vertex colour's
/// rgb) and opacity (its alpha), clipped by a mask channel drawn first, its scalp band or its neck's fade, faded at a
/// bust's lower edge, blended premultiplied over what is drawn before.
pub const DRAW: &str = r#"
shader_type canvas_item;
render_mode blend_premul_alpha, unshaded;

uniform sampler2D atlas : filter_linear_mipmap, repeat_disable;
// The mask channel this draw is clipped by, the size of her canvas in it.
uniform sampler2D mask : filter_linear, repeat_disable;
// 0 not clipped, 1 by the mask, 2 by the mask and her scalp's band, 3 only where the mask is at least `painted`, 4 only
// where it is not.
uniform int clip = 0;
uniform float painted = 0.0;
uniform vec2 canvas_size = vec2(1.0);
// Her scalp over her face: (start, end) of the band down the back hair's height, its place in the atlas (y, h).
uniform vec4 crown = vec4(0.0);
// Her neck fading into her top: the band (start, end) and the contour's span (left, right) across it; its place in
// the atlas; the contour's 16 columns' (start, end).
uniform bool neck = false;
uniform vec4 neck_band = vec4(0.0);
uniform vec4 neck_rect = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec2 neck_columns[16];
// A bust fades out over this share of her canvas's height at its bottom (0: she stands, no fade).
uniform float bottom_fade = 0.0;

varying vec2 canvas_uv;
varying vec4 draw_state;

// The atlas's regions are 8 pixels apart: read no coarser than level 1.5, so a region drawn small does not take in
// its neighbours (as the player's sampler's lod_max_clamp). Her painted mouth's block is read from its own texture.
uniform sampler2D mouth : filter_linear_mipmap, repeat_disable;
uniform vec4 mouth_block = vec4(0.0);

vec4 atlas_at(vec2 uv) {
	vec2 size = vec2(textureSize(atlas, 0));
	vec2 dx = dFdx(uv * size);
	vec2 dy = dFdy(uv * size);
	float lod = clamp(0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-8)), 0.0, 1.5);
	if (mouth_block.z > 0.0) {
		vec2 local = (uv - mouth_block.xy) / mouth_block.zw;
		if (all(greaterThanEqual(local, vec2(0.0))) && all(lessThan(local, vec2(1.0)))) {
			return textureLod(mouth, local, lod);
		}
	}
	return textureLod(atlas, uv, lod);
}

void vertex() {
	canvas_uv = VERTEX / canvas_size;
	draw_state = COLOR;
}

float neck_opacity(vec2 uv) {
	vec2 local = (uv - neck_rect.xy) / neck_rect.zw;
	vec2 band = neck_band.xy;
	if (neck_band.w > neck_band.z) {
		float column = clamp((local.x - neck_band.z) / (neck_band.w - neck_band.z), 0.0, 1.0) * 15.0;
		int left = min(int(floor(column)), 14);
		band = mix(neck_columns[left], neck_columns[left + 1], column - float(left));
	}
	return 1.0 - smoothstep(band.x, band.y, local.y);
}

void fragment() {
	vec4 color = atlas_at(UV);
	color.rgb *= draw_state.rgb;
	float k = draw_state.a;
	if (clip >= 3) {
		// All of it where her face covers enough to hide it (3), or everywhere else (4).
		k *= (texture(mask, canvas_uv).a >= painted) == (clip == 3) ? 1.0 : 0.0;
	} else if (clip >= 1) {
		k *= texture(mask, canvas_uv).a;
	}
	if (clip == 2 && crown.y > crown.x) {
		k *= 1.0 - smoothstep(crown.x, crown.y, (UV.y - crown.z) / crown.w);
	}
	if (neck) {
		k *= neck_opacity(UV);
	}
	if (bottom_fade > 0.0) {
		k *= smoothstep(0.0, 1.0, (1.0 - canvas_uv.y) / bottom_fade);
	}
	COLOR = color * k;
}
"#;

/// A draw into one mask channel (its own viewport): the atlas's alpha times the draw's weight (the vertex colour's
/// alpha), cut at a quarter for her face's silhouette, blended `src + dst · (1 − src)`.
pub const MASK: &str = r#"
shader_type canvas_item;
render_mode blend_premul_alpha, unshaded;

uniform sampler2D atlas : filter_linear_mipmap, repeat_disable;
uniform bool silhouette = false;

varying float weight;

// The atlas's regions are 8 pixels apart: read no coarser than level 1.5, so a region drawn small does not take in
// its neighbours (as the player's sampler's lod_max_clamp). Her painted mouth's block is read from its own texture.
uniform sampler2D mouth : filter_linear_mipmap, repeat_disable;
uniform vec4 mouth_block = vec4(0.0);

vec4 atlas_at(vec2 uv) {
	vec2 size = vec2(textureSize(atlas, 0));
	vec2 dx = dFdx(uv * size);
	vec2 dy = dFdy(uv * size);
	float lod = clamp(0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-8)), 0.0, 1.5);
	if (mouth_block.z > 0.0) {
		vec2 local = (uv - mouth_block.xy) / mouth_block.zw;
		if (all(greaterThanEqual(local, vec2(0.0))) && all(lessThan(local, vec2(1.0)))) {
			return textureLod(mouth, local, lod);
		}
	}
	return textureLod(atlas, uv, lod);
}

void vertex() {
	weight = COLOR.a;
}

void fragment() {
	float a = atlas_at(UV).a * weight;
	if (silhouette) {
		a = step(0.25, a);
	}
	COLOR = vec4(a);
}
"#;
