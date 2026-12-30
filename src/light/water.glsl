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
        // white horses in the wind of the open fjord, foam below the falls.
        // They ride on the crests of the longest swell (`wave` above): small
        // wisps, soft in front, strands of foam behind them along the wind,
        // gone after two seconds. None in the lee of quays, island and arch.
        float t = WatCfg.x;
        float lee = smoothstep(105.0, 200.0, length((p - vec2(-20.0, 60.0)) * vec2(0.6, 1.0)));
        float horse = 0.0;
        if (lee > 0.0 && d < 900.0) {
            vec2 e = vec2(dot(q, vec2(0.80, 0.60)), dot(q, vec2(-0.60, 0.80)));
            float gust = smoothstep(0.35, 0.75, noise(p * 0.017 + vec2(t * 0.03, 0.0)));
            // (which crest, how far behind it in m; a stretch of 3.4 m along it)
            float crest = e.x / 9.0 + t * 0.17507 - 0.25;
            vec2 cell = vec2(floor(crest + 0.5), floor(e.y / 3.4));
            float behind = (crest - cell.x) * 9.0;
            vec4 h = fract(sin(vec4(dot(mod(cell, 211.0), vec2(12.99, 78.23))) + vec4(0.0, 1.7, 3.1, 4.9)) * vec4(437.58, 397.29, 541.37, 613.73));
            float age = t * 0.45 + h.x * 7.0;
            float some = fract(sin(mod(floor(age), 61.0) * 7.13 + h.y * 41.0) * 437.58);
            age = fract(age);
            // what is smaller than a dot is wider and fainter
            float px = d * 0.0016;
            float side = 0.22 + 0.38 * h.z;
            float across = (e.y / 3.4 - cell.y - 0.5) * 3.4 + (h.w - 0.5) * 1.1;
            float x = behind + (h.y - 0.5) * 1.6 + across * across * 0.35;
            float body = x < 0.0 ? exp(-x * x / (0.045 + px * px)) : exp(-x / (0.35 + 1.1 * age + px));
            body *= exp(-across * across / (side * side + px * px)) * side / (side + px * 0.6);
            // (bubbles in front, drawn out into threads that wander)
            float bend = noise(vec2(e.y * 1.3, x * 1.1) + h.xy * 30.0);
            float strands = noise(vec2(e.y * 4.0 + bend * 3.5, x * 1.5 + h.x * 30.0)) * 0.55 + noise(vec2(e.y * 9.0, x * 5.0) + bend * 4.0) * 0.45;
            strands = mix(smoothstep(0.22, 0.85, strands), 0.5, clamp(px * 4.0, 0.0, 1.0));
            horse = body * strands * step(1.0 - 0.34 * gust * lee, some) * smoothstep(0.0, 0.18, age) * (1.0 - smoothstep(0.35, 1.0, age));
            horse *= 1.2 * smoothstep(3.0, 4.1, depth) * (1.0 - smoothstep(450.0, 900.0, d));
        }
        vec4 a = vec4(length(p - vec2(-113.0, -303.0)) / 17.0, length(p - vec2(137.0, -325.0)) / 10.0, length(p - vec2(334.0, -265.0)) / 9.0, length(p - vec2(223.0, 74.0)) / 9.0);
        float foot = min(min(a.x, a.y), min(a.z, a.w));
        float churn = 0.0;
        if (foot < 1.8) {
            // whole where it falls in, lace further out
            float lace = noise(p * 0.9 + vec2(t * 0.35, -t * 0.2)) * 0.5 + noise(p * 2.7 - vec2(t * 0.3, t * 0.5)) * 0.3 + noise(p * 7.0 + t * 0.6) * 0.2;
            churn = exp(-foot * foot * 1.6) * mix(1.0, smoothstep(0.25, 0.80, lace), smoothstep(0.1, 0.7, foot)) * (1.0 - smoothstep(1.2, 1.8, foot));
        }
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
