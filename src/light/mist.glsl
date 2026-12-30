// clouds that hang on the walls of a fjord: how much of one lies before p,
// d metres away, at time t
float ms_h(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    vec4 h = fract(sin(mod(vec4(i.x, i.x + 1.0, i.x, i.x + 1.0), 97.0) * 12.99 + mod(vec4(i.y, i.y, i.y + 1.0, i.y + 1.0), 89.0) * 78.23) * 437.58);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}
float ms_bank(vec3 p, float d, float t) {
    if (p.y < 45.0 || d < 90.0) return 0.0;
    vec2 q = p.xz + vec2(t * 1.1, t * 0.3);
    float wide = ms_h(q / 310.0 + 3.0);
    float n = wide * 0.5 + ms_h(vec2(q.x + q.y * 0.6, p.y * 2.1 - q.y) / 118.0) * 0.32 + ms_h(vec2(q.x - q.y * 0.5, p.y * 2.6 + q.y) / 41.0) * 0.18;
    float y = p.y + (n - 0.5) * 150.0;
    // a torn band, clear rock over it, and the tops in the clouds
    float band = smoothstep(95.0, 165.0, y) * (1.0 - smoothstep(190.0, 290.0, y)) * smoothstep(0.42, 0.66, n);
    float top = smoothstep(300.0, 640.0, y) * 0.82;
    return max(band * 0.85, top) * smoothstep(90.0, 420.0, d);
}
