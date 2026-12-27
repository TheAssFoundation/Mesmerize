// Mesmerize glass lens (edge refraction of liquidGL, MIT). lens: refraction, bevel depth, bevel width,
// aberration. lens2: magnify, tilt x (degrees), tilt y, margin in px (0: no lens): how far
// the blurred copy reaches past the surface.
uniform vec4 lens;
uniform vec4 lens2;
// lens3: reveal (opacity of the glass layer), shape (1: the kite pointer, 2 to 3: glass_mask, from 10: the clock's digits, in
// glass_mask, 10 less px deep where that is 1), view angle of the stone, how much finer its grain is.
uniform vec4 lens3;
// lens4: tint over the blurred backdrop, premultiplied.
uniform vec4 lens4;
// lens5: the display's left, top, right and bottom edge, from the centre of the surface. The blurred copy has nothing
// real beyond them, only the last row of pixels repeated.
uniform vec4 lens5;

// One edge of the kite pointer's outline (convex, clockwise on screen). d: distance inside, n: outward normal.
void kite_edge(vec2 p, vec2 a, vec2 b, inout float d, inout vec2 n) {
    vec2 e = normalize(b - a);
    vec2 inward = vec2(-e.y, e.x);
    float dist = dot(p - a, inward);
    if (dist < d) {
        d = dist;
        n = -inward;
    }
}

// The kite pointer at `q`: distance inside its outline, outward normal.
vec3 kite_shape(vec2 q, vec2 size) {
    float d = 1.0e6;
    vec2 n = vec2(0.0, 1.0);
    kite_edge(q, vec2(0.02, 0.03) * size, vec2(0.76, 0.37) * size, d, n);
    kite_edge(q, vec2(0.76, 0.37) * size, vec2(0.81, 0.60) * size, d, n);
    kite_edge(q, vec2(0.81, 0.60) * size, vec2(0.66, 0.96) * size, d, n);
    kite_edge(q, vec2(0.66, 0.96) * size, vec2(0.30, 0.97) * size, d, n);
    kite_edge(q, vec2(0.30, 0.97) * size, vec2(0.09, 0.84) * size, d, n);
    kite_edge(q, vec2(0.09, 0.84) * size, vec2(0.02, 0.03) * size, d, n);
    return vec3(d, n);
}

// The outline of the pointer, from its picture (pointer_glass.rs).
uniform sampler2D glass_mask;

// The mask at `q`; its alpha is how much of the pixel the pointer covers.
vec4 pointer_mask(vec2 q, vec2 size) {
    vec2 uv = q / size;
    vec2 in_picture = step(vec2(0.0), uv) * step(uv, vec2(1.0));
    return texture2D(glass_mask, uv) * vec4(1.0, 1.0, 1.0, in_picture.x * in_picture.y);
}

// How dark the shadow around the digits is.
uniform float glass_shadow;

bool glass_text() {
    return lens3.y > 9.5;
}

// The pointer shape, or the digits, at `q`: distance inside its outline, outward normal, how much of the pixel it covers.
vec4 pointer_shape(vec2 q, vec2 size) {
    vec4 mask = pointer_mask(q, size);
    if (lens3.y < 1.5) return vec4(kite_shape(q, size), mask.a);
    return vec4(mask.r * (glass_text() ? lens3.y - 10.0 : 0.5 * min(size.x, size.y)), 2.0 * mask.gb - 1.0, mask.a);
}

// The edge of the digits over their body `color` (premultiplied), lit from above on the left, and the shadow around them.
// On something bright the edge is dark instead.
vec4 text_finish(vec4 color, vec2 q, vec2 size, vec4 behind) {
    float deep = lens3.y - 10.0;
    vec4 mask = pointer_mask(q, size);
    vec2 n = 2.0 * mask.gb - 1.0;
    float inside = mask.r * deep;
    float line = max(0.045 * deep, 1.0);
    float lit = dot(n, normalize(vec2(-0.55, -0.85)));
    float edge = 1.0 - smoothstep(0.6 * line, 1.8 * line, inside);
    float slope = 1.0 - smoothstep(0.0, 0.42 * deep, inside);
    float lum = dot(behind.rgb / max(behind.a, 0.02), vec3(0.2126, 0.7152, 0.0722));
    float on_bright = smoothstep(0.55, 0.85, lum);
    float light = edge * (0.34 + 0.62 * lit * lit) * (1.0 - 0.55 * on_bright) + 0.20 * slope * slope * max(lit, 0.0);
    float dark = 0.42 * edge * on_bright + 0.16 * slope * slope * max(-lit, 0.0);
    color = mix(color, vec4(0.0, 0.0, 0.0, 1.0) * mask.a, dark);
    color = mix(color, vec4(1.0) * mask.a, clamp(light, 0.0, 1.0));
    // the mask outside: how far away the digits are; from a little higher up, as if lit from there
    vec4 above = pointer_mask(q - vec2(0.0, 0.12 * deep), size);
    float near = above.a > 0.5 ? 1.0 : 1.0 - above.r;
    float shadow = glass_shadow * near * near * near;
    return color + vec4(0.0, 0.0, 0.0, shadow) * (1.0 - color.a);
}

// The pointer's outline over its body `color` (premultiplied): dark, and bright where `behind` is dark, or a dark
// stone would be lost there. In 24ths of the picture, as `outline` in pointer_glass.rs.
vec4 pointer_outline(vec4 color, vec2 q, vec2 size, vec4 behind) {
    if (glass_text()) return text_finish(color, q, size, behind);
    vec4 mask = pointer_mask(q, size);
    float inside = 12.0 * mask.r;
    float lum = dot(behind.rgb / max(behind.a, 0.02), vec3(0.2126, 0.7152, 0.0722));
    float on_dark = 1.0 - smoothstep(0.38, 0.50, lum);
    float dark = (1.0 - smoothstep(0.35, 0.90, inside)) * (1.0 - on_dark);
    float light = 0.85 * (1.0 - smoothstep(0.60, 1.40, inside)) * on_dark;
    return mix(color, vec4(vec3(0.92 * light / max(dark + light, 0.001)), 1.0) * mask.a, dark + light);
}

// How far across a pointer of short side `short_side` is where it is thickest, on the scale of the arrow (1).
float pointer_thickness() {
    return lens3.y < 1.5 ? 1.0 : clamp((lens3.y - 2.0) / 0.62, 0.12, 1.0);
}

// How deep `p` (from the centre) lies inside the rounded box of half size `b`: 0 at the rim. At the rim this is the
// surface's own outline; further in, its corners get rounder, so there is no crease along the diagonals.
float lens_depth(vec2 p, vec2 b, vec4 radii) {
    float r = p.x > 0.0 ? (p.y > 0.0 ? radii.z : radii.y) : (p.y > 0.0 ? radii.w : radii.x);
    r = min(r, min(b.x, b.y));
    vec2 q = abs(p) - b + r;
    float d = r - min(max(q.x, q.y), 0.0) - length(max(q, 0.0));
    // over this width; it is 0 at the rim and has no crease of its own there either
    float k = max(r - 0.5 * min(q.x + q.y, 0.0) - length(max(q, 0.0)), 0.0);
    float h = max(k - abs(q.x - q.y), 0.0) / max(k, 0.0001);
    return d - 0.25 * h * h * k;
}

// Outward normal of the outline that runs through `p`. Shorter than 1 where outlines from opposite sides meet.
vec2 lens_outward(vec2 p, vec2 b, vec4 radii) {
    vec2 e = vec2(1.0, 0.0);
    return 0.5 * vec2(lens_depth(p - e.xy, b, radii) - lens_depth(p + e.xy, b, radii),
        lens_depth(p - e.yx, b, radii) - lens_depth(p + e.yx, b, radii));
}

// Where a pane at `p` looks into the copy because of magnify and tilt, relative to `p`. The enlarged part has the
// outline of the pane: nothing moves at the rim, all of it from a quarter of the short side further in. With refraction
// it begins inside the bevel: there the two pull opposite ways and would cancel each other.
vec2 lens_magnify(vec2 p, vec2 b, float depth) {
    float short_side = 2.0 * min(b.x, b.y);
    vec2 tilt = vec2(tan(radians(lens2.y)), tan(radians(lens2.z))) * 0.05 * short_side;
    // In a long pane the shift levels off: at the ends of a panel it would be hundreds of pixels within a rim of ten.
    vec2 from_middle = p / sqrt(1.0 + p * p / (short_side * short_side));
    float begin = lens.z * short_side * clamp(lens.x / 0.3, 0.0, 1.0);
    return from_middle * (1.0 / lens2.x - 1.0) * smoothstep(begin, 0.25 * short_side + 0.5 * begin, depth) - tilt;
}

// How far a pane bends what is behind it at `p`, `d` deep: outwards, most at the rim.
vec2 lens_bend(vec2 p, vec2 b, vec4 radii, float d) {
    float short_side = 2.0 * min(b.x, b.y);
    float edge = 1.0 - smoothstep(0.0, max(lens.z * short_side, 1.0), d);
    float amount = (edge * lens.x + pow(edge, 10.0) * lens.y) * short_side;
    // Eased towards the end of the copy instead of cut there: a cut smears its last pixels over the rim.
    float reach = 0.5 * d + 0.9 * lens2.w;
    return lens_outward(p, b, radii) * amount * reach / max(amount + reach, 0.0001);
}

// No sample leaves the blurred copy, and what would lie beyond the edge of the display is mirrored there: a cut would
// smear its last row of pixels over the pane.
vec2 lens_limit(vec2 p, vec2 b, vec2 shift) {
    vec2 edge = b + vec2(max(lens2.w - 1.0, 0.0));
    vec2 at = clamp(p + shift, -edge, edge);
    at = lens5.xy + abs(at - lens5.xy);
    at = lens5.zw - abs(lens5.zw - at);
    return at - p;
}
