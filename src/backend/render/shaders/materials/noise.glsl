// The random numbers under every pattern of the stones, looked up instead of worked out again for each pixel of
// each frame. materials.rs fills the table once (noise_table): 512 x 512 cells, the numbers mineral.glsl's own
// mineralHash gives, so the stones keep their look. Left half: mineralHash of a cell and of its neighbours to the
// right, below, and both. Right half: the two numbers that place a crystal in its cell (geoCells).
uniform sampler2D mat_noise;

float mineralGrain(vec2 p) {
  vec2 cell = floor(p);
  vec2 f = p - cell;
  f = f * f * (3. - 2. * f);
  vec4 corners = texture2D(mat_noise, (fract(cell / 512.) + .5 / 512.) * vec2(.5, 1.));
  vec2 rows = mix(corners.rb, corners.ga, f.x);
  return mix(rows.x, rows.y, f.y);
}

vec2 mineralSite(vec2 cell) {
  return texture2D(mat_noise, (fract(cell / 512.) + .5 / 512.) * vec2(.5, 1.) + vec2(.5, 0.)).rg;
}

// The patterns kept in textures: see bake.glsl.
#if BAKE == 1
// Which of the textures is drawn: 0, 1, 2.
uniform float mat_layer;
vec4 mat_pack0, mat_pack1, mat_pack2;
#elif BAKE == 2
uniform sampler2D mat_bake0;
uniform sampler2D mat_bake1;
uniform sampler2D mat_bake2;
// Logical pixels the textures cover.
uniform vec2 mat_bake_size;
#endif
