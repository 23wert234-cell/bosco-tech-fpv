    // the old light ends here; see light.rs
    vec3 alb = lt_lin(clamp(albedo, 0.0, 1.0));
    // grass: the lower half of the atlas' left side, and the sheet of short blades
    bool grass = textureSize(Texture, 0).x < 1024 || (uv.y > 0.5 && uv.y < 0.75 && uv.x < 0.5);
    if (grass) alb *= LtLawn;
    float ao = 1.0;
    if (RtCfg.x >= 0.5) {
        vec2 ruv = clamp((wpos.xz - RtBounds.xy) * RtBounds.zw, 0.002, 0.998);
        ao = mix(0.70, 1.0, texture2D(RtMap, ruv).g);
    }
    // leaves stand every way around the crown's own roundness, and let some
    // of the sun through
    float nl = dot(N, sdir);
    vec3 at = wpos + sdir * 0.55;
    float sun = mix(0.22 - 0.14 * LtLow, 1.0 - 0.42 * LtLow, LtLevel < 1.5 || LtLevel < 2.5 && d > 20.0 ? lt_sun1(at) : lt_sun(at, sdir));
    float wrap = clamp(nl * 0.62 + 0.38, 0.0, 1.0);
    // blades shade each other: no brighter than the ground between them
    if (grass) wrap = 0.15 + 0.68 * max(nl, 0.0);
    float through = pow(max(dot(vdir, sdir), 0.0), 3.0) * (0.35 + 0.65 * FolCfg.w);
    vec3 yellow = alb * vec3(1.25, 1.30, 0.55);
    float open = LtLevel < 1.5 ? ao : lt_open(wpos, N) * ao;
    vec3 lit = alb * (grass ? 1.7 : 1.0) * (LtAmb * ((0.62 + 0.38 * N.y) * (0.45 + 0.55 * open)) + LtGnd * (0.35 - 0.25 * N.y));
    lit += LtSun * sun * (alb * wrap * 1.05 + yellow * (through * 0.75 + (grass ? 0.02 : 0.10)));
    if (BoomCol.r > 0.0) {
        vec3 bl = BoomAt.xyz - wpos;
        float bk = max(1.0 - length(bl) / BoomAt.w, 0.0);
        lit += alb * BoomCol * (1.5 / LtExpo * bk * bk * (0.35 + 0.65 * max(dot(N, normalize(bl)), 0.0)));
    }
    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    float fade_edge = 1.0 - smoothstep(FolCfg.z * 0.80, FolCfg.z, d);
    float k = clamp(f * 0.94 + 0.06 * clamp(d / 280.0, 0.0, 1.0), 0.0, 0.96);
    gl_FragColor = vec4(lt_view(lt_air(lit, vdir, k)), fade_edge);
}
