    vec4 color;
    float lens_clip = 1.0;
    float kite_d = 1.0e6;
    vec2 kite_n = vec2(0.0, 1.0);
    if (lens3.y > 0.5) {
        vec2 q = (input_to_geo * vec3(v_coords, 1.0)).xy * geo_size;
        vec4 shape = pointer_shape(q, geo_size);
        kite_d = shape.x;
        kite_n = shape.yz;
        lens_clip = shape.w;
    }
    if (lens2.w > 0.0) {
        vec2 g0 = (input_to_geo * vec3(0.0, 0.0, 1.0)).xy;
        vec2 g1 = (input_to_geo * vec3(1.0, 1.0, 1.0)).xy;
        vec2 tex_per_px = 1.0 / ((g1 - g0) * geo_size);
        vec2 p = ((input_to_geo * vec3(v_coords, 1.0)).xy - vec2(0.5)) * geo_size;
        vec2 b = 0.5 * geo_size;
        float short_side = min(geo_size.x, geo_size.y);
        vec2 base;
        vec2 bend;
        if (lens3.y > 0.5) {
            // the pointer is small: the whole body bends, strongest at the rim; so do the strokes of a digit
            float across = glass_text() ? 1.6 * (lens3.y - 10.0) : pointer_thickness() * short_side;
            float edge = 1.0 - smoothstep(0.0, 0.42 * across, kite_d);
            base = lens_magnify(p, b, 1.0e6);
            bend = kite_n * edge * max(lens.x, 0.12) * 2.2 * across;
        } else {
            float d = max(lens_depth(p, b, corner_radius), 0.0);
            base = lens_magnify(p, b, d);
            bend = lens_bend(p, b, corner_radius, d);
        }
        vec2 chroma = bend * lens.w;
        color = texture2D(tex, v_coords + lens_limit(p, b, base + bend) * tex_per_px);
        if (lens.w > 0.0) {
            color.r = texture2D(tex, v_coords + lens_limit(p, b, base + bend - chroma) * tex_per_px).r;
            color.b = texture2D(tex, v_coords + lens_limit(p, b, base + bend + chroma) * tex_per_px).b;
        }
    } else {
        color = texture2D(tex, v_coords);
    }
    color.rgb = color.rgb * (1.0 - lens4.a) + lens4.rgb * color.a;
    color *= lens3.x * lens_clip;
    if (lens3.y > 0.5)
        color = pointer_outline(color, (input_to_geo * vec3(v_coords, 1.0)).xy * geo_size, geo_size, texture2D(tex, v_coords));
