// Mesmerize glass lens (edge refraction of liquidGL, MIT). lens: refraction, bevel depth, bevel width,
// aberration. lens2: magnify, tilt x (degrees), tilt y, margin in px (0: no lens).
uniform vec4 lens;
uniform vec4 lens2;
// lens3: reveal (opacity of the glass layer), shape (1: the kite pointer), view angle of the stone, how much
// finer its grain is.
uniform vec4 lens3;
// lens4: tint over the blurred backdrop, premultiplied.
uniform vec4 lens4;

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
