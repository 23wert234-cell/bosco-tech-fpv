    // the old light ends here; see light.rs
    vec3 R = reflect(-V, N);
    R.y = abs(R.y);
    vec3 up = vec3(0.0, 1.0, 0.0);
    float open = lt_open(wpos, up);
    float sun = lt_sun(wpos, up);
    vec3 sky = lt_mirror(normalize(R), clamp(0.04 + d * 0.0006, 0.0, 0.35), open);
    if (LtV[21].w > 0.5) sky = mix(sky, lt_sky(normalize(R)), smoothstep(30.0, 120.0, d));
    if (LtV[21].w > 1.5) {
        // a fjord: dark walls stand in it to the north and south
        vec2 to = normalize(R.xz + 0.0001);
        float high = 0.13 + 0.50 * smoothstep(0.0, 1.0, abs(to.y)) + (noise(to * 5.0 + 3.0) - 0.5) * 0.16;
        vec3 rock = vec3(0.105, 0.110, 0.095) * (LtAmb + LtSun * 0.16);
        sky = mix(rock, sky, smoothstep(high - 0.10, high + 0.12, normalize(R).y));
    }
    // what comes back out of the water: little, and green or brown
    float deep = clamp(1.0 - exp(-max(depth, 0.0) * 0.55), 0.0, 1.0);
    vec3 light = LtAmb * open + LtSun * (max(LtDir.y, 0.0) * sun);
    vec3 own = lt_lin(clamp(color.rgb, 0.0, 1.0));
    // peat and glacier meal
    if (LtV[21].w > 1.5) own *= vec3(1.0, 0.62, 0.42);
    vec3 body = mix(own * 1.9 + vec3(0.010, 0.016, 0.012), own * 0.8, deep) * light;
    vec3 col = mix(body, sky, fres);
    float rs = max(dot(R, LtDir), 0.0);
    float wide = 1.0 + d * 0.01;
    col += LtSun * (sun * (pow(rs, 420.0 / wide) * 9.0 / wide + pow(rs, 40.0) * 0.05));
    float alpha = mix(0.35 + 0.60 * deep, 1.0, fres);
    if (WatCfg.y > 0.5 && WatCfg.z < 1.5) {
        float lap = 0.16 + 0.07 * sin(WatCfg.x * 0.9 + warp * 12.0);
        float foam = (1.0 - smoothstep(lap * 0.4, lap * 1.9, depth)) * smoothstep(0.30, 0.65, noise(p * 2.3 + WatCfg.x * 0.12));
        col = mix(col, light * 0.72, foam * 0.65);
        alpha = max(alpha, foam * 0.8);
    }
    if (LtV[21].w > 1.5 && CamPos.y > wpos.y) {
        // white horses in the wind of the open fjord, foam below the falls
        vec2 e = vec2(p.x * 0.8 + p.y * 0.6, p.y * 0.8 - p.x * 0.6);
        float t = WatCfg.x;
        float crest = noise(vec2(e.x * 0.42 - t * 0.55, e.y * 0.13)) * 0.6 + noise(vec2(e.x * 1.7 - t * 0.9, e.y * 0.55)) * 0.4;
        float gust = noise(p * 0.021 + vec2(-t * 0.03, 0.0));
        float fine = noise(e * vec2(5.0, 2.4) - vec2(t * 0.8, 0.0)) * 0.6 + noise(e * 9.0) * 0.4;
        // (only out in the open: between island and quay it is calmer)
        float out_there = smoothstep(20.0, 110.0, length(p - vec2(-10.0, 70.0)));
        float horse = smoothstep(0.76, 0.86, crest + 0.22 * (gust - 0.5)) * smoothstep(0.25, 0.75, fine + 0.15) * smoothstep(3.0, 4.1, depth) * (0.25 + 0.75 * out_there) * (1.0 - smoothstep(90.0, 420.0, d)) * 0.75;
        vec4 a = vec4(length(p - vec2(-113.0, -303.0)) / 17.0, length(p - vec2(137.0, -325.0)) / 10.0, length(p - vec2(334.0, -265.0)) / 9.0, length(p - vec2(223.0, 74.0)) / 9.0);
        float foot = min(min(a.x, a.y), min(a.z, a.w));
        float churn = (1.0 - smoothstep(0.4, 1.5, foot + 0.8 * (noise(p * 0.6 + t * 0.4) - 0.5)));
        white = max(white, max(horse, churn * 1.3));
    }
    col = mix(col, light * 0.78, min(white, 1.6) * 0.5);
    alpha = max(alpha, white * 0.6);
    // (a pond ends in wet mud)
    alpha *= WatCfg.z < 1.5 ? smoothstep(-0.04, 0.10, depth) : smoothstep(0.0, 0.42, depth);
    // (nothing of the piles is seen deep down)
    if (LtV[21].w > 1.5) alpha = mix(alpha, 1.0, smoothstep(0.8, 3.0, depth));
    if (CamPos.y < wpos.y) {
        vec3 B = normalize(vec3(g.x * 3.0, 1.0, g.y * 3.0));
        float window = smoothstep(0.58, 0.80, -dot(B, V));
        col = mix(LtHaze * 0.8, LtZen + LtSun * 0.15, window);
        alpha = 1.0;
    }
    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    gl_FragColor = vec4(lt_view(lt_air(col, -V, f * 0.92)), alpha);
}
