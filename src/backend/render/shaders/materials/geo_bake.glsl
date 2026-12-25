// As bake.glsl, for the geological stones: what shadeGeological works out for the pattern (a GeoSurface), packed
// into one or two textures and read back. Only the variants the compositor draws (variant 0, structure 1).
// Seen straight on: the slight change of a sheen with the view angle at the very rim is left out.
#if BAKE == 1 && MATERIAL != 16 && MATERIAL != 21
void geoWrite(GeoSurface g) {
#if MATERIAL == 17 // emerald: how much garden
  mat_pack0 = vec4((g.fill - .2) / .42, 0., 0., 1.);
#elif MATERIAL == 28 // snowflake obsidian: colour, flake
  mat_pack0 = vec4(g.body, (g.fill - .9) / .1);
#elif MATERIAL == 30 // moldavite
  mat_pack0 = vec4(.5 + g.bend / 60., .6 * g.light, 30. * g.gloss);
  mat_pack1 = vec4((1. - g.fill / .12) / .6, (1. - g.body.g / .42) / .3, g.internal.g / .102, 1.);
#elif MATERIAL == 31 // tektite: streaks, pits
  mat_pack0 = vec4((g.body.r - .10) / .06, g.light, 0., 1.);
#elif MATERIAL == 32 // Libyan desert glass: milk, specks, bubbles
  float milk = (g.scatter - .2) / .6;
  mat_pack0 = vec4(milk, (g.fill - .1 - .55 * milk) / (.9 - .55 * milk), g.internal.r / .072, 1.);
#elif MATERIAL == 33 // pumice: brightness
  mat_pack0 = vec4(g.body.r, 0., 0., 1.);
#elif MATERIAL == 34 // granite
  mat_pack0 = vec4(g.body * sqrt(g.light), g.fill);
  mat_pack1 = vec4(.5 + g.bend / 12., 4. * (g.gloss + .75 * g.internal.g), g.roughness);
#elif MATERIAL == 35 // marble
  mat_pack0 = vec4(g.body, (g.fill - .72) / .18);
  mat_pack1 = vec4(.5 + g.bend / 40., (1.2 - g.depth) / .4, g.roughness);
#elif MATERIAL == 36 // basalt
  mat_pack0 = vec4(g.body, g.light);
#elif MATERIAL == 41 // malachite: colour, silk
  mat_pack0 = vec4(g.body, 25. * g.gloss);
#elif MATERIAL == 42 // lapis: colour, sparkle
  mat_pack0 = vec4(g.body, 2. * g.internal.r);
#elif MATERIAL == 46 // pyrite
  mat_pack0 = vec4(g.body, g.metal);
  mat_pack1 = vec4(.5 + g.bend / 16., 10. * g.gloss, 1.);
#else // travertine, jasper: colour
  mat_pack0 = vec4(g.body, 1.);
#endif
}
#elif BAKE == 2
void geoRead(vec2 local, vec2 screen, vec2 backdropSize, float broad, float fine, vec2 flow,
             inout GeoSurface g, inout float ior) {
  vec4 a = texture2D(mat_bake0, local / mat_bake_size);
#if MATERIAL == 16 || MATERIAL == 30 || MATERIAL == 34 || MATERIAL == 35 || MATERIAL == 46
  vec4 b = texture2D(mat_bake1, local / mat_bake_size);
#endif
#if MATERIAL == 16
  ior = 2.42;
  g.body = vec3(.97, .98, 1.);
  g.absorption = vec3(.02, .02, .03);
  g.fill = .03;
  g.roughness = .02;
  vec2 direction = (a.rg - .5) * 3.;
  g.internal = 1.6 * (mineralLinearSample(screen + direction * 26., backdropSize) * (.35 + .25 * a.b) + .4 * b.rgb);
  g.bend = direction * 6.5;
#elif MATERIAL == 17
  ior = 1.58;
  g.body = mix(vec3(.06, .42, .24), vec3(.52, .76, .60), a.r * .6);
  g.absorption = vec3(2.3, .32, 1.5) * (.75 + .5 * broad);
  g.fill = .2 + .42 * a.r;
  g.roughness = .08;
  g.scatter = .12 + .5 * a.r;
  g.bend = flow * 6. * a.r;
#elif MATERIAL == 21
  ior = 1.76;
  g.body = vec3(.30, .03, .05);
  g.absorption = vec3(.42, 2.9, 2.4);
  g.fill = .3;
  g.roughness = .05;
  vec2 direction = (a.rg - .5) * 3.;
  g.internal = vec3(.7, .224, .112)
    * (mineralLinearSample(screen + direction * 18., backdropSize) * (.35 + .25 * a.b) + .11 * a.a);
  g.bend = direction * 2.7;
#elif MATERIAL == 28
  ior = 1.49;
  g.body = a.rgb;
  g.absorption = vec3(2., 1.85, 1.65);
  g.fill = .9 + .1 * a.a;
  g.roughness = .1 + .65 * a.a;
#elif MATERIAL == 30
  ior = 1.49;
  g.body = vec3(.30, .42, .12) * (1. - .3 * b.g);
  g.absorption = vec3(1.25, .38, 1.75);
  g.fill = .12 * (1. - .6 * b.r);
  g.roughness = .12;
  g.bend = (a.rg - .5) * 60.;
  g.light = a.b / .6;
  g.gloss = a.a / 30.;
  g.depth = .6 + .8 * broad;
  g.internal = vec3(.09, .102, .072) * b.b;
#elif MATERIAL == 31
  ior = 1.50;
  g.body = vec3(.10, .075, .05) + vec3(.06, .045, .025) * a.r;
  g.absorption = vec3(1.4, 1.75, 2.2);
  g.fill = .9 - .3 * smoothstep(.6, .9, broad);
  g.roughness = .35;
  g.light = a.g;
#elif MATERIAL == 32
  ior = 1.46;
  g.body = mix(mix(vec3(.94, .88, .58), vec3(.97, .94, .80), a.r), vec3(.25, .18, .10), a.g);
  g.absorption = vec3(.04, .18, .85);
  g.fill = mix(.1 + .55 * a.r, 1., a.g);
  g.scatter = .2 + .6 * a.r;
  g.roughness = .2;
  g.internal = vec3(.9, .85, .7) * .08 * a.b;
#elif MATERIAL == 33
  ior = 1.50;
  g.body = vec3(1., .975, .9) * a.r;
  g.fill = .97;
  g.roughness = 1.;
  g.light = .9 + .1 * fine;
#elif MATERIAL == 34
  float quartz = 1. - smoothstep(.45, .85, a.a);
  g.body = a.rgb;
  g.fill = a.a;
  g.bend = (b.rg - .5) * 12.;
  g.gloss = b.b / 4.;
  g.roughness = b.a;
  g.absorption = mix(vec3(2.), vec3(.6, .6, .55), quartz);
  g.scatter = .5 - .25 * quartz;
#elif MATERIAL == 35
  ior = 1.58;
  g.body = a.rgb;
  g.fill = .72 + .18 * a.a;
  g.bend = (b.rg - .5) * 40.;
  g.scatter = .65;
  g.absorption = vec3(.44, .44, .476); // the matrix without its faint mottle
  g.depth = 1.2 - .4 * b.b;
  g.roughness = b.a;
#elif MATERIAL == 36
  ior = 1.60;
  g.body = a.rgb;
  g.light = a.a;
  g.fill = 1.;
  g.roughness = .5;
#elif MATERIAL == 39
  ior = 1.60;
  g.body = a.rgb;
  g.fill = 1.;
  g.roughness = .45;
#elif MATERIAL == 41
  ior = 1.80;
  g.body = a.rgb;
  g.gloss = a.a / 25.;
  g.fill = 1.;
  g.roughness = .15;
#elif MATERIAL == 42
  ior = 1.50;
  g.body = a.rgb;
  g.internal = vec3(1., .82, .37) * .5 * a.a;
  g.fill = 1.;
  g.roughness = .2;
#elif MATERIAL == 44
  ior = 1.54;
  g.body = a.rgb;
  g.fill = 1.;
  g.roughness = .3;
#elif MATERIAL == 46
  ior = 2.;
  g.body = a.rgb;
  g.metal = a.a;
  g.bend = (b.rg - .5) * 16.;
  g.gloss = b.b / 10.;
  g.fill = 1.;
  g.roughness = .1;
#endif
}
#endif

