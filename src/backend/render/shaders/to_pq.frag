// SPDX-License-Identifier: GPL-3.0-only
// Mesmerize Auto FSR: a surface in linear light, encoded as PQ (SMPTE ST 2084) in BT.2020 for the upscaler.

#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform mat3 to_pq; // the surface's primaries to BT.2020, and its unit to 10000 cd/m2

void main() {
    vec3 y = pow(clamp(to_pq * texture2D(tex, v_coords).rgb, 0.0, 1.0), vec3(0.1593017578125));
    gl_FragColor = vec4(pow((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y), vec3(78.84375)), 1.0);
}
