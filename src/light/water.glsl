    // the old light ends here; see light.rs
    vec3 R = reflect(-V, N);
    R.y = abs(R.y);
    vec3 up = vec3(0.0, 1.0, 0.0);
    float open = lt_open(wpos, up);
    float sun = lt_sun(wpos, up);
    vec3 sky = lt_mirror(normalize(R), clamp(0.04 + d * 0.0006, 0.0, 0.35), open);
    if (LtV[21].w > 0.5) sky = mix(sky, lt_sky(normalize(R)), smoothstep(30.0, 120.0, d));
    // what comes back out of the water: little, and green or brown
    float deep = clamp(1.0 - exp(-max(depth, 0.0) * 0.55), 0.0, 1.0);
    vec3 light = LtAmb * open + LtSun * (max(LtDir.y, 0.0) * sun);
    vec3 own = lt_lin(clamp(color.rgb, 0.0, 1.0));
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
    col = mix(col, light * 0.78, white * 0.5);
    alpha = max(alpha, white * 0.6);
    // (a pond ends in wet mud)
    alpha *= WatCfg.z < 1.5 ? smoothstep(-0.04, 0.10, depth) : smoothstep(0.0, 0.42, depth);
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
