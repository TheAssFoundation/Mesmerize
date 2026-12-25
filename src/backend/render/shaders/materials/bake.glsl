// The patterns of jade, patina, marble and labradorite do not change from frame to frame, and they were most of
// the work. They are drawn once (BAKE 1) into up to three textures, by the full shaders of Mineral Glass, and
// read back for every frame (BAKE 2). What lives stays live: the backdrop, the rim, the light and the sweep.
// BAKE 0 works everything out per pixel (the glass pointer, and where the textures cannot be made).
// Pixel n of the textures is pixel n of the surface: a pattern starts at the surface's top left corner.
// The textures are declared in noise.glsl, ahead of the stones.

MineralBody matJade(vec2 local, float pixelWidth, float seed, vec2 parallax, MineralDetail s) {
#if BAKE == 2 && MATERIAL == 4
  vec4 a = texture2D(mat_bake0, local / mat_bake_size);
  vec4 b = texture2D(mat_bake1, local / mat_bake_size);
  return MineralBody(a.rgb, vec3(.80, 1., .88) * (.45 + .9 * clamp(s.e.y, 0., 1.)), a.a, b.r, 1., .25 * b.g);
#else
  return jadeBody(local, pixelWidth, seed, parallax, s);
#endif
}

MineralBody matPatina(vec2 local, float pixelWidth, float seed, MineralDetail s) {
#if BAKE == 2 && MATERIAL == 5
  vec4 a = texture2D(mat_bake0, local / mat_bake_size);
  float oxide = a.a;
  vec3 sheen = mix(vec3(1., .52, .30) * (.35 + 1.1 * clamp(s.c.z, 0., 1.)),
    vec3(.45, .82, .70) * (1. - .85 * clamp(s.c.w, 0., 1.)), oxide);
  // the relief's light is in the colour already
  return MineralBody(a.rgb / .6, sheen, mix(.90, .84, oxide), mix(.10, .30, oxide), 1.,
    .25 * texture2D(mat_bake1, local / mat_bake_size).r);
#else
  return patinaBody(local, pixelWidth, seed, s);
#endif
}

vec3 matLabradorite(vec2 local, float pixelWidth, float seed, float view, float spectralOffset,
                    out vec3 body, out float fill) {
#if BAKE == 2 && MATERIAL == 8
  vec4 a = texture2D(mat_bake0, local / mat_bake_size);
  vec4 b = texture2D(mat_bake1, local / mat_bake_size);
  vec4 c = texture2D(mat_bake2, local / mat_bake_size);
  body = a.rgb;
  fill = mix(.88, .99, a.a);
  // From here as labradoriteFlash, at a spectral offset of 0.
  float angle = .63 * view + (b.r - .5) / .3;
  float flash = 1. - smoothstep(.01, .48, abs(angle));
  float halo = 1. - smoothstep(.14, .66, abs(angle));
  float hue = b.b / .8 + .58 * angle;
  vec3 fire = mix(vec3(.030,.060,.59), vec3(.014,.27,1.18), smoothstep(.21, .48, hue));
  fire = mix(fire, vec3(.042,.56,.74), smoothstep(.45, .76, hue));
  fire = mix(fire, vec3(.76,.36,.060), smoothstep(.77, .86, b.a / .8 + .21 * angle));
  return (fire * (.85 * flash + .15 * halo) * b.g * 2. + vec3(.21,.26,.29) * (c.r * (.13 + flash) + c.g))
    * (1. - a.a);
#else
  return labradoriteFlash(local, pixelWidth, seed, view, spectralOffset, body, fill);
#endif
}
