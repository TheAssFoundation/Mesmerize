// The patterns of the stones do not change from frame to frame, and they were most of the work. Where it saves
// a tenth of a millisecond on a 4K layer they are drawn once (BAKE 1) into up to three textures, by the full
// shaders of Mineral Glass, and read back for every frame (BAKE 2). What lives stays live: the backdrop, the
// rim, the light and the sweep.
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

// Ruby: zoning and flecks, how the flecks answer the backdrop's light, the flash of each fleck and
// its hue, and the two planes of inclusions.
#if MATERIAL == 12 && BAKE == 1
void gemWrite(vec2 local, float pixelWidth, float bodyMix, float dark, float bright, float inclusion,
              float seed, vec4 gemstone) {
  float response = dark > 0. ? (bright / dark - 1.) / .80 : 0.;
  vec4 near = gemInclusionPlane(local + vec2(1.05, -.63), pixelWidth, 0., gemstone.w, .23, vec3(1.));
  vec4 far = gemInclusionPlane(mat2(.94,.34,-.34,.94) * (local + vec2(3.9, -2.34)) + vec2(41., 63.),
    pixelWidth, 0., gemstone.w, .78, vec3(1.));
  mat_pack0 = vec4(bodyMix, dark / .468, response / .4, (1. - far.a) * (1. - near.a));
  mat_pack1 = vec4(inclusion * (1. - smoothstep(.035, .29, abs(.79 * seed - .39))), smoothstep(-.45, .45, .26 * seed),
    1.8 * near.r, 1.8 * far.r * (1. - near.a));
}
#elif MATERIAL == 12 && BAKE == 2
void gemRead(vec4 a, vec4 b, float backdropLight, vec4 gemstone, inout vec3 body, inout vec3 internal) {
  body = mix(vec3(.23,.018,.060), vec3(.68,.068,.13), a.r);
  vec3 fleck = vec3(.36,.013,.042) * a.g * 1.3;
  float response = .4 * a.b * smoothstep(.025, .90, backdropLight);
  internal = mix(fleck, vec3(fleck.r), .075 * response) * (1. + .80 * response);
  internal += mix(vec3(.31,.012,.028), vec3(.57,.075,.18), b.g) * b.r * gemstone.z * .28;
}
#endif
