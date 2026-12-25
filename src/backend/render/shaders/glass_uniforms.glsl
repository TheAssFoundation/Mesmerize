// Mesmerize glass lens (edge refraction of liquidGL, MIT). lens: refraction, bevel depth, bevel width,
// aberration. lens2: magnify, tilt x (degrees), tilt y, margin in px (0: no lens): how far
// the blurred copy reaches past the surface.
uniform vec4 lens;
uniform vec4 lens2;
// lens3: reveal (opacity of the glass layer), shape (1: the kite pointer), view angle of the stone, how much
// finer its grain is.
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
// outline of the pane: nothing moves at the rim, all of it from a quarter of the short side on.
vec2 lens_magnify(vec2 p, vec2 b, float depth) {
    float short_side = 2.0 * min(b.x, b.y);
    vec2 tilt = vec2(tan(radians(lens2.y)), tan(radians(lens2.z))) * 0.05 * short_side;
    // In a long pane the shift levels off: at the ends of a panel it would be hundreds of pixels within a rim of ten.
    vec2 from_middle = p / sqrt(1.0 + p * p / (short_side * short_side));
    return from_middle * (1.0 / lens2.x - 1.0) * smoothstep(0.0, 0.25 * short_side, depth) - tilt;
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
