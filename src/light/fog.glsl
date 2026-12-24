    // the old light ends here; see light.rs
    float ao = 1.0;
#ifndef WALL
    vec3 N0 = N;
    if (dot(v_nrm.xyz, v_nrm.xyz) > 0.1) N0 = normalize(v_nrm.xyz);
    else { N0 = lt_face(wpos, vdir); N = N0; }
#endif
#ifdef GROUND
    // the mesh carries a little of the sun already: take it out again
    float flat_k = max(0.42 + 0.58 * max(sdir.y, 0.0), 0.2);
    float baked = 0.76 + 0.24 * (0.42 + 0.58 * max(dot(N0, sdir), 0.0)) / flat_k;
    vec3 alb = lt_lin(clamp(c.rgb / max(baked * SunColor, vec3(0.2)), 0.0, 1.0));
#else
    vec3 alb = lt_lin(clamp(c.rgb, 0.0, 1.0));
#endif
    if (RtCfg.x >= 0.5) {
        vec2 ruv = clamp((wpos.xz - RtBounds.xy) * RtBounds.zw, 0.002, 0.998);
        vec4 rt = texture2D(RtMap, ruv);
        float cell_top = RtYRange.x + rt.a / max(RtYRange.y, 1e-5);
        ao = mix(mix(0.75, 1.0, rt.g), 1.0, smoothstep(cell_top - 2.0, cell_top - 0.3, wpos.y));
    }
    vec3 lit;
    float f0 = 0.04;
#ifdef WALL
    // panes are smooth and dark, and mirror what is around
    N = normalize(mix(N, N0, glass * 0.9));
    rough = mix(rough, 0.06, step(0.5, glass));
    f0 = mix(f0, 0.09, glass);
    lit = lt_shade(alb, N0, N, wpos, vdir, rough, f0, ao);
    lit = mix(lit, lt_lin(glow) * 1.5, step(0.01, glow.r));
#else
    lit = lt_shade(alb, N0, N, wpos, vdir, rough, f0, ao);
#endif
    if (BoomCol.r > 0.0) {
        vec3 bl = BoomAt.xyz - wpos;
        float bk = max(1.0 - length(bl) / BoomAt.w, 0.0);
        lit += alb * BoomCol * (2.0 * bk * bk * (0.35 + 0.65 * max(dot(N, normalize(bl)), 0.0)));
    }
    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    float haze_amt = clamp(f * 0.94 + 0.06 * clamp(d / 280.0, 0.0, 1.0), 0.0, 0.96);
#ifdef GROUND
    c.a = 1.0;
#endif
    gl_FragColor = vec4(lt_view(lt_air(lit, vdir, haze_amt)), c.a);
}
