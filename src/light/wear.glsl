// Relief and age of a surface, by material. For any shader, before lt_shade:
//   lt_foot = height above the foot of the wall in metres, if known
//   lt_edge = 0..1, how close a path or a wall is, for lawns, if known
//   lt_wear(LT_..., alb, N, rough, N0, wpos, d, how_much);
// how_much: 1 is a place somebody looks after, 2 one nobody does, 0 as new.
// Everything is placed by world position and fades before it could shimmer.
float lt_foot = -1.0;
float lt_edge = 0.0;
// share of the usual distance on the default step, for places with much in view
float lt_reach = 1.0;
// 1 on grown rock: its faces turn all the time, so the picture may not
float lt_grown = 0.0;
// what lt_open said, so lt_shade does not ask again
float lt_seen = -1.0;

vec3 lt_age(vec2 p, vec2 dx, vec2 dy, vec2 k) {
    return textureGrad(LtMat, vec3(p * k, LT_AGE), dx * k, dy * k).rgb;
}
// tilts N by the slope of a height in metres
vec3 lt_bump(vec3 N, vec3 P, float h) {
    vec3 a = dFdx(P);
    vec3 b = dFdy(P);
    vec3 u = cross(b, N);
    vec3 v = cross(N, a);
    float det = dot(a, u);
    vec3 g = (u * dFdx(h) + v * dFdy(h)) * sign(det) / max(abs(det), 1e-9);
    float l = length(g);
    return normalize(N - g * (min(l, 0.7) / max(l, 1e-6)));
}
// is there nothing over the point, looking from above
float lt_clear(vec3 P) {
    vec2 l = (P.xz - LtV[12].yz) * LtV[12].x;
    return lt_tap(vec3(l * 0.25 + 0.75, LtV[13].x - P.y * LtV[12].w));
}

void lt_wear(float which, inout vec3 alb, inout vec3 N, inout float rough, vec3 N0, vec3 P, float d, float how) {
    // the default step looks less far
    float far = LtLevel < 1.5 ? (abs(N0.y) < 0.7 ? 45.0 : 34.0) * lt_reach : LtLevel < 2.5 ? min(130.0, abs(N0.y) < 0.7 ? lt_far : lt_far * 0.756) : 130.0;
    if (LtHasMat < 0.5 || d > far || how <= 0.0) return;
    float k = min(how, 2.0) * (1.0 - smoothstep(far * 0.5, far, d));
    float dim = far * 0.55;
    float near = LtLevel < 1.5 ? 1.0 - smoothstep(8.0, 18.0, d) : 1.0 - smoothstep(14.0, 38.0, d);
    bool known = LtV[13].y > 0.5 && max(abs(P.x - LtV[12].y), abs(P.z - LtV[12].z)) * LtV[12].x < 0.9;
    vec3 dust = vec3(0.30, 0.25, 0.185);
    if (abs(N0.y) < 0.7) {
        vec3 along = normalize(vec3(-N0.z, 0.0, N0.x) + vec3(1e-5, 0.0, 0.0));
        vec2 p = lt_grown > 0.5 ? (abs(N0.x) > abs(N0.z) ? P.zy : P.xy) : vec2(dot(P, along), P.y);
        vec2 dx = dFdx(p);
        vec2 dy = dFdy(p);
        vec3 b = lt_age(p, dx, dy, vec2(0.19));
        float run = LtLevel < 1.5 && d > 28.0 ? 0.5 : lt_age(p, dx, dy, vec2(0.27, 0.041)).g;
        // earth splashed up the foot, and what the rain brings from the roof
        float foot = 0.0;
        float eave = 0.0;
        if (lt_foot >= 0.0) foot = 1.0 - smoothstep(0.05, 0.30 + 0.75 * b.r, lt_foot);
        else if (known && d < dim) {
            vec3 q = P + N0 * 0.5;
            foot = 1.0 - lt_clear(q - vec3(0.0, 0.20 + 0.60 * b.r, 0.0));
            if (foot > 0.0) foot *= lt_clear(q + vec3(0.0, 0.4, 0.0));
        }
        if (known && d < dim) eave = lt_clear(P - N0 * 0.5 + vec3(0.0, 0.25 + 1.7 * run, 0.0));
        float wet = smoothstep(0.52, 0.86, run);
        float lum = dot(alb, vec3(0.3, 0.6, 0.1));
        // no wall has one colour
        alb *= 1.0 + k * (0.34 * (b.r - 0.5) + 0.10 * (run - 0.5));
        alb *= mix(vec3(1.0), vec3(0.70, 0.66, 0.60), k * (0.16 * wet + 0.42 * wet * eave));
        alb = mix(alb, mix(alb * 0.55, dust, 0.40), min(k * 0.50 * foot * (0.55 + 0.9 * b.r), 0.85));
        if (LtLevel > 1.5 && known && d < 35.0) {
            // corners get knocked
            vec3 q = P - N0 * 0.4 + vec3(0.0, 0.3, 0.0);
            float side = 0.10 + 0.22 * b.r;
            float c = max(lt_clear(q + along * side), lt_clear(q - along * side)) * (1.0 - lt_clear(q));
            alb = mix(alb, vec3(lum * 1.15 + 0.03), k * 0.30 * c * smoothstep(0.50, 0.60, b.r));
        }
        if (near > 0.0) {
            // trowel and mould leave a surface uneven; joints lie deeper
            float deep = which == LT_BRICK ? 0.010 : which == LT_CONCRETE ? 0.012 : which == LT_ROCK ? 0.020 : 0.007;
            N = lt_bump(N, P, near * (deep * b.r + (which == LT_BRICK ? 0.0 : 0.012) * lum));
        }
        return;
    }
    if (N0.y < 0.0) return;
    vec2 p = P.xz;
    vec2 dx = dFdx(p);
    vec2 dy = dFdy(p);
    const mat2 T = mat2(0.829, 0.559, -0.559, 0.829);
    vec3 w = lt_age(T * p, T * dx, T * dy, vec2(0.047));
    vec3 s = d < dim ? lt_age(p, dx, dy, vec2(0.27)) : vec3(0.5);
    lt_seen = lt_open(P, N0);
    // dirt gathers beside walls and under trees
    float nook = 1.0 - lt_seen;
    float stone = smoothstep(0.60, 0.72, s.b) * near;
    float h = 0.0;
    if (which == LT_LAWN || which == LT_WILD || which == LT_SAND || which == LT_GRAVEL) {
        if (which == LT_LAWN || which == LT_WILD) {
            // trodden to the earth here and there, mostly where one walks
            float bare = smoothstep(0.69, 0.87, w.r * 0.55 + s.r * 0.38 + 0.20 * nook + 0.34 * lt_edge) * min(k, 1.0);
            vec3 earth = vec3(0.185, 0.130, 0.078) * (0.65 + 0.7 * s.r);
            alb = mix(alb, earth, 0.85 * bare);
            stone *= bare;
            h = -0.02 * bare;
        } else {
            alb *= 1.0 + k * 0.30 * (w.r - 0.5);
            stone *= 0.7;
        }
        alb = mix(alb, vec3(0.33, 0.30, 0.25) * (0.7 + 0.6 * w.g), 0.75 * stone);
        if (near > 0.0) N = lt_bump(N, P, near * (h + 0.012 * s.r + 0.016 * stone));
        return;
    }
    // paved: asphalt, slabs, roofs
    float tar = float(which == LT_ASPHALT);
    float lum = dot(alb, vec3(0.3, 0.6, 0.1));
    alb *= 1.0 + k * ((0.22 + 0.16 * tar) * (w.r - 0.5) + 0.16 * (s.r - 0.5));
    float crack = (1.0 - smoothstep(0.16, 0.42, s.b)) * smoothstep(0.46, 0.60, w.g) * near * (0.35 + 0.65 * tar);
    float spot = smoothstep(0.66, 0.80, s.r * 0.45 + w.g * 0.60);
    alb *= 1.0 - k * (0.45 * crack + 0.20 * spot);
    if (tar > 0.5 && d < dim) {
        // places mended with fresher asphalt, square and few
        vec2 c = p / 11.0;
        vec2 i = floor(c);
        vec4 r = fract(vec4(0.7548, 0.5698, 0.4384, 0.3247) * (i.x * 7.13 + i.y * 3.71 + i.x * i.y * 0.37));
        vec2 e = abs((fract(c) - 0.5) * 11.0 - (r.xy - 0.5) * 5.0) - vec2(0.5 + 1.4 * r.z, 0.4 + 1.0 * r.x);
        float o = max(e.x, e.y) + 0.10 * (s.r - 0.5);
        float px = 0.01 + d * 0.002;
        alb *= 1.0 - step(0.72, r.w) * k * (0.20 * smoothstep(px, -px, o) + 0.22 * smoothstep(0.02 + px, 0.02, abs(o)));
    }
    // dust, and in the joints and corners earth
    float gap = (1.0 - tar) * smoothstep(0.05, 0.22, 0.42 - lum) * near;
    alb = mix(alb, dust, k * min(0.10 * smoothstep(0.45, 0.8, w.r) + 0.30 * nook * smoothstep(0.35, 0.7, s.r) + 0.25 * gap, 0.6));
    stone *= smoothstep(0.58, 0.74, w.r + 0.35 * nook) * min(k, 1.0);
    // one in six is a dry leaf
    vec3 bit = fract(w.g * 37.0) < 0.17 ? vec3(0.23, 0.115, 0.04) : vec3(0.20, 0.185, 0.165);
    alb = mix(alb, bit, 0.8 * stone);
    rough = min(rough + 0.12 * k * w.r, 1.0);
    if (near > 0.0) N = lt_bump(N, P, near * (0.007 * s.r + 0.010 * stone - 0.008 * crack + (1.0 - tar) * 0.018 * lum));
}
