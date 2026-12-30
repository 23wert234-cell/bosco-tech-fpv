// clouds that hang on the walls of a fjord: how much of one lies before p,
// d metres away, at time t
float ms_h(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    vec4 h = fract(sin(mod(vec4(i.x, i.x + 1.0, i.x, i.x + 1.0), 97.0) * 12.99 + mod(vec4(i.y, i.y, i.y + 1.0, i.y + 1.0), 89.0) * 78.23) * 437.58);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}
// spray at the foot of the high falls (`FALLS` in places/fjord.rs): x, z, how
// wide and how high
float ms_foot(vec3 p, vec4 f) {
    vec3 q = vec3((p.xz - f.xy) / f.z, max(p.y, 0.0) / f.w);
    return exp(-dot(q, q));
}
float ms_spray(vec3 p, float d) {
    float s = ms_foot(p, vec4(-113.0, -303.0, 26.0, 30.0)) + ms_foot(p, vec4(137.0, -325.0, 15.0, 17.0)) + ms_foot(p, vec4(334.0, -265.0, 14.0, 15.0)) + ms_foot(p, vec4(223.0, 74.0, 14.0, 16.0));
    return min(s, 1.0) * 0.72 * smoothstep(12.0, 70.0, d);
}
float ms_bank(vec3 p, float d, float t) {
    float spray = ms_spray(p, d);
    if (p.y < 45.0 || d < 90.0) return spray;
    vec2 q = p.xz + vec2(t * 1.1, t * 0.3);
    float wide = ms_h(q / 310.0 + 3.0);
    float n = wide * 0.5 + ms_h(vec2(q.x + q.y * 0.6, p.y * 2.1 - q.y) / 118.0) * 0.32 + ms_h(vec2(q.x - q.y * 0.5, p.y * 2.6 + q.y) / 41.0) * 0.18;
    float y = p.y + (n - 0.5) * 150.0;
    // a torn band, clear rock over it, and the tops in the clouds
    float band = smoothstep(95.0, 165.0, y) * (1.0 - smoothstep(190.0, 290.0, y)) * smoothstep(0.42, 0.66, n);
    float top = smoothstep(300.0, 640.0, y) * 0.82;
    return max(max(band * 0.85, top) * smoothstep(90.0, 420.0, d), spray);
}
