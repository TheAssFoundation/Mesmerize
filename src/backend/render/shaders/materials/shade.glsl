// One pixel of glass. `d` is negative inside; `screen` is the pixel's place in the blurred copy, `extent` its size.
vec3 mat_shade(vec2 local, vec2 size, float d, vec2 normal, vec2 screen, vec2 extent) {
    float reference = min(size.x, size.y);
    float bevel = 0.10 * reference;
    float bezel = 0.025 * reference;
    float band = 0.10 * reference;
    float inside = max(-d, 0.0);
    float falloff = lgRefractionFalloff(inside, bevel, band);
    vec2 fringe = normal * (0.0125 * reference * mat.y * falloff) / extent;
    float refraction_band = 1.0 - smoothstep(0.0, band, inside);
    float px = mat.w;
    vec3 c;
#if MATERIAL == 0
    // Acrylic: a clear pane whose circular rim bends the backdrop.
    float rim = 1.0 - clamp(inside / bevel, 0.0, 1.0);
    float crown = 1.0 - sqrt(max(0.0, 1.0 - rim * rim));
    vec2 uv = (screen - normal * 0.032 * mat.x * falloff * (3.5 * band + 16.0 * bezel * crown)) / extent;
    c = lgOpticalDecode(lgSplitOpticalBackdrop(lgOpticalBackdrop(uv), uv, fringe));
#elif MATERIAL == 2 || MATERIAL == 3
    OpalMaterial preset = OpalMaterial(vec4(1.0, 1.0, 1.0, MATERIAL == 3 ? 1.0 : 0.0), P_OPTICS, P_DETAIL,
        vec4(P_SURFACE.xy, bevel, P_SURFACE.w));
    preset.optics.z *= mat.x;
    c = shadeOpal(local, d, normal, px, screen, extent, preset, refraction_band, bezel, fringe, P_FLECKS, P_GEMSTONE);
#elif MATERIAL >= 16
    c = shadeGeological(local, size, d, normal, px, screen, extent, MATERIAL - 16, bevel, refraction_band, bezel,
        fringe, mat.x, 0.0, P_SURFACE, P_FLECKS.xy, 0.0);
#else
    c = shadeMineral(local, d, normal, px, screen, extent, MATERIAL - 4, bevel, refraction_band, bezel, fringe,
        mat.x, lens3.z, P_DETAIL.xyz, P_FLECKS, P_GEMSTONE, 7.0,
        MineralDetail(P_DETAIL, P_SURFACE, P_FLECKS, P_GEMSTONE, P_EXTRA));
#endif
    // no text on the pointer: there the stone keeps its own tone
    if (lens3.y < 0.5) c = lgOpticalInkContrast(c);
    if (inside < bezel) c = lgHighlight(c, inside, normal, bezel, 0.1);
    return lgOpticalEncode(c);
}

// Distance to the rounded box (negative inside) and the outward normal. radii: top left, top right, bottom right, bottom left.
vec3 mat_box(vec2 p, vec2 b, vec4 radii) {
    float r = p.x > 0.0 ? (p.y > 0.0 ? radii.z : radii.y) : (p.y > 0.0 ? radii.w : radii.x);
    r = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + r;
    vec2 corner = max(q, 0.0);
    float len = length(corner);
    vec2 n = len > 0.001 ? corner / len : (q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0));
    return vec3(min(max(q.x, q.y), 0.0) + len - r, n * vec2(p.x < 0.0 ? -1.0 : 1.0, p.y < 0.0 ? -1.0 : 1.0));
}

#if BAKE == 1
float mat_dither(vec2 cell) {
    vec3 p = fract(vec3(cell.xyx) * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

// One of the textures of bake.glsl for the pattern at `local`. A grain of less than one step hides the steps of
// eight bits in soft gradients.
vec4 mat_bake(vec2 local) {
    float px = mat.w;
#if MATERIAL == 4 || MATERIAL == 5
    MineralDetail detail = MineralDetail(P_DETAIL, P_SURFACE, P_FLECKS, P_GEMSTONE, P_EXTRA);
#endif
#if MATERIAL == 4
    MineralBody stone = jadeBody(local, px, 7.0, vec2(0.0), detail);
    mat_pack0 = vec4(stone.body, stone.fill);
    mat_pack1 = vec4(stone.scatter, 4.0 * stone.gloss, 0.0, 1.0);
#elif MATERIAL == 5
    MineralBody stone = patinaBody(local, px, 7.0, detail);
    mat_pack0 = vec4(0.6 * stone.body * sqrt(stone.light), (stone.scatter - 0.10) / 0.20);
    mat_pack1 = vec4(4.0 * stone.gloss, 0.0, 0.0, 1.0);
#elif MATERIAL == 8
    vec3 body;
    float fill;
    labradoriteFlash(local, px, 7.0, 0.0, 0.0, body, fill);
#elif MATERIAL == 7 || MATERIAL == 12
    shadeMineral(local, -2048.0, vec2(0.0, 1.0), px, vec2(1.0), vec2(2.0), MATERIAL - 4, 1.0, 0.0, 0.0, vec2(0.0), 1.0,
        0.0, P_DETAIL.xyz, P_FLECKS, P_GEMSTONE, 7.0, MineralDetail(P_DETAIL, P_SURFACE, P_FLECKS, P_GEMSTONE, P_EXTRA));
#elif MATERIAL == 2 || MATERIAL == 3
    OpalMaterial preset = OpalMaterial(vec4(1.0, 1.0, 1.0, MATERIAL == 3 ? 1.0 : 0.0), P_OPTICS, P_DETAIL,
        vec4(P_SURFACE.xy, 0.0, P_SURFACE.w));
    shadeOpal(local, -2048.0, vec2(0.0, 1.0), px, vec2(1.0), vec2(2.0), preset, 0.0, 0.0, vec2(0.0), P_FLECKS, P_GEMSTONE);
#elif MATERIAL >= 16
    shadeGeological(local, vec2(4096.0), -2048.0, vec2(0.0, 1.0), px, vec2(1.0), vec2(2.0), MATERIAL - 16, 1.0, 0.0,
        1.0, vec2(0.0), 0.0, 0.0, P_SURFACE, P_FLECKS.xy, 0.0);
#endif
    vec4 layer = mat_layer < 0.5 ? mat_pack0 : mat_layer < 1.5 ? mat_pack1 : mat_pack2;
    return layer + (mat_dither(floor(local / px)) - 0.5) / 255.0;
}
#endif
