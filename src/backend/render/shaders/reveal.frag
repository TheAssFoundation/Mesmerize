#version 100

//_DEFINES_

precision highp float;

varying vec2 v_coords;

// The desktop, and what was on the display before it: the login screen's wallpaper and clock.
uniform sampler2D tex;
uniform sampler2D before;
// px
uniform vec2 size;
// Where the front of the glass is, and how wide the glass is, in px. Right of the front there is still the old picture.
uniform float front;
uniform float bar;
// Colour fringe, 0 to 1.
uniform float fringe;

uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

vec3 desktop(float x, float y) {
    // mirrored at the edge of the display instead of smeared
    float u = abs(x) / size.x;
    return texture2D(tex, vec2(1.0 - abs(1.0 - u), y)).rgb;
}

void main() {
    float x = v_coords.x * size.x;
    float y = v_coords.y;
    float behind = front - x;
    vec3 color;
    if (behind < 0.0) {
        color = texture2D(before, v_coords).rgb;
        // the glass lies on the old picture
        float shade = 1.0 - clamp(-behind / (0.45 * bar), 0.0, 1.0);
        color *= 1.0 - 0.38 * shade * shade;
    } else if (behind < bar) {
        // The lens of liquidGL (naughtyduk/liquidGL, MIT): bent outwards at both rims, clear in the middle.
        float half_bar = 0.5 * bar;
        float side = (half_bar - behind) / half_bar;
        float inside = half_bar - abs(side) * half_bar;
        float edge = 1.0 - smoothstep(0.0, 0.62 * half_bar, inside);
        float bend = sign(side) * (0.55 * edge + 0.75 * pow(edge, 10.0)) * bar;
        // and it enlarges a little
        bend -= side * half_bar * 0.18 * (1.0 - edge);
        float split = 0.16 * fringe * bend + 0.012 * bar * fringe * side;
        color = vec3(desktop(x + bend - split, y).r, desktop(x + bend, y).g, desktop(x + bend + split, y).b);
        float line = max(0.012 * bar, 1.0);
        float rim = 1.0 - smoothstep(0.5 * line, 2.2 * line, inside);
        float sheen = pow(max(0.0, 1.0 - abs(side - 0.55) * 2.6), 2.0);
        color = mix(color, vec3(1.0), 0.05 + 0.10 * sheen + rim * (side > 0.0 ? 0.62 : 0.34));
        color *= 1.0 - 0.16 * edge * (1.0 - rim) * step(side, 0.0);
    } else {
        color = texture2D(tex, v_coords).rgb;
        float shade = 1.0 - clamp((behind - bar) / (0.30 * bar), 0.0, 1.0);
        color *= 1.0 - 0.22 * shade * shade;
    }
    gl_FragColor = vec4(color, 1.0) * alpha;
}
