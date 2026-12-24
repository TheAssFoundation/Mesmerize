// Mineral Glass materials in the compositor: what the shared material code expects from its host.
// Lengths are logical pixels, y down. The look follows effect/shaders/{optical-backdrop,distort,finish,
// highlight,optical-material}.glsl of Mineral Glass (GPL-3.0-or-later); the colour space is this compositor's.

// refraction gain (1 = as calibrated), colour fringe gain (1 = as calibrated), light text (1) or dark (0), px per device px.
uniform vec4 mat;
// The frame's primaries -> linear sRGB, in which the stones are coloured, and back. Column-major.
uniform mat3 mat_to_srgb;
uniform mat3 mat_from_srgb;

#define opticalLightInk (mat.z > 0.5)

// The backdrop at the pixel itself: stands in where a sample falls outside the output.
vec3 mat_here;

vec3 lgOpticalDecode(vec3 c) {
    return mat_to_srgb * (sign(c) * pow(abs(c), vec3(2.2)));
}

vec3 lgOpticalEncode(vec3 c) {
    return pow(max(mat_from_srgb * c, vec3(0.0)), vec3(1.0 / 2.2));
}

vec3 lgOpticalBackdrop(vec2 uv) {
    vec4 c = texture2D(tex, clamp(uv, 0.0, 1.0));
    return mix(mat_here, c.rgb / max(c.a, 0.02), smoothstep(0.02, 0.2, c.a));
}

vec3 lgOpticalBackdropLinear(vec2 uv) {
    return max(lgOpticalDecode(lgOpticalBackdrop(uv)), 0.0);
}

vec3 lgSplitOpticalBackdrop(vec3 color, vec2 uv, vec2 separation) {
    if (dot(separation, separation) > 0.0) {
        color.r = lgOpticalBackdrop(uv - separation).r;
        color.b = lgOpticalBackdrop(uv + separation).b;
    }
    return color;
}

float lgRefractionFalloff(float inside, float bevel, float band) {
    if (bevel <= 0.0 || band <= 0.0) return 0.0;
    float edge = 1.0 - smoothstep(0.0, bevel, inside);
    float refraction = 1.0 - smoothstep(0.0, band, inside);
    return edge * edge * mix(edge, refraction, 0.5);
}

vec3 lgHighlight(vec3 color, float inside, vec2 normal, float width, float strength) {
    float rim = 1.0 - smoothstep(0.0, max(width, 0.0001), inside);
    float angular = 0.65 + 0.55 * clamp(-normal.y * 0.5 + 0.5, 0.0, 1.0);
    return mix(color, vec3(0.87, 0.93, 1.0), clamp(rim * strength * angular, 0.0, 0.95));
}

// Keep text on the glass readable in both themes, whatever is behind and whatever the stone's own tone.
vec3 lgOpticalInkContrast(vec3 c) {
    if (opticalLightInk) {
        float lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
#if PALE
        // Mineral Glass turns the text dark on a pale stone; the text here is the theme's. A cap would
        // flatten the stone to grey, so all of it gets darker and keeps its grain.
        c *= 0.18 * pow(max(lum, 0.001), 0.8) / max(lum, 0.001);
        lum = dot(c, vec3(0.2126, 0.7152, 0.0722));
#endif
        return c * min(1.0, 0.18 / max(lum, 0.001));
    }
    return 0.22 + 0.78 * c;
}
