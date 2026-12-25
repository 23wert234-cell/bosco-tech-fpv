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
#ifdef GROUND
    // the photo of the ground is a few metres wide: near by a finer one on top
    lt_soak = 0.78;
    // the worn path of the course: 0 at its edge, 1 in the middle
    float lt_worn = 0.0;
    float lt_path = dot(v_nrm.xyz, v_nrm.xyz) < 0.1 ? 1.0 - 4.0 * abs(v_nrm.x) : -1.0;
    if (lt_path > -0.5 && LtSoil == LT_WILD) {
        // trodden earth in the middle, and grass creeps in from both sides
        vec3 meadow = lt_lin(clamp((color.rgb - 0.06) / 0.45, 0.0, 1.0)) / max(lt_lin(color.rgb), vec3(1e-3)) * alb * 0.8;
        float worn = smoothstep(0.22, 0.42, lt_path + (macro_n - 0.5) * 0.35 + (noise(wpos.xz * 0.45) - 0.5) * 0.35 + (noise(wpos.xz * 1.9) - 0.5) * 0.16);
        vec3 earth = vec3(0.078, 0.056, 0.036) * (0.75 + 0.5 * noise(wpos.xz * 0.30));
        alb = mix(meadow, earth * (0.7 + bump_l), worn);
        lt_edge = 1.0 - abs(2.0 * worn - 1.0);
        lt_worn = worn;
    }
    if (LtHasMat > 0.5 && LtSoil > -0.5 && d < 160.0) {
        // (a ragged border: grass hangs over the rock)
        bool steep = N0.y + (macro_n - 0.5) * 0.16 + (bump_l - 0.4) * 0.20 < 0.74;
        float k = 1.0 - d / 160.0;
        vec2 p = steep ? (abs(N0.x) > abs(N0.z) ? wpos.zy : wpos.xy) : wpos.xz;
        vec3 t = lt_tex2(steep ? LT_ROCK : LtSoil, p, dFdx(p), dFdy(p), steep ? 4.6 : 2.3, macro_n);
        if (LtSoil == LT_WILD) {
            // its blurred dots give way to the sharp scan near by
            float mean = dot(textureLod(Texture, wpos.xz * RtCfg.y, 6.0).rgb, vec3(0.299, 0.587, 0.114));
            float near = 1.0 - smoothstep(20.0, 90.0, d);
            float ratio = clamp(mean / max(dot(tex_c.rgb, vec3(0.299, 0.587, 0.114)), 0.02), 0.3, 3.0);
            alb *= mix(1.0, ratio * ratio, 0.85 * near);
            N = normalize(mix(N, N0, 0.8 * near));
        }
        alb *= mix(1.0, t.x, 0.95 * k);
        if (LtSoil == LT_WILD && !steep) {
            // moss, dry grass and soil take turns
            float m = noise(wpos.xz * 0.19);
            float e = smoothstep(0.52, 0.66, m * 0.6 + macro_n * 0.4 + (t.x - 1.0) * 0.12);
            alb = mix(alb, mix(vec3(0.115, 0.082, 0.048), vec3(0.155, 0.150, 0.055), smoothstep(0.35, 0.65, macro_n)) * t.x, 0.55 * e * k);
            alb *= mix(1.0, 0.82 + 0.36 * noise(wpos.xz * 0.9), k);
        }
        vec3 a = steep && abs(N0.x) > abs(N0.z) ? vec3(0.0, 0.0, 1.0) : vec3(1.0, 0.0, 0.0);
        N = normalize(N + (a * t.y - (steep ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0)) * t.z) * (1.1 * k));
        if (!steep) lt_wear(LtSoil, alb, N, rough, N0, wpos, d, 1.0);
    }
#ifdef ARENA
    // the walls around an arena are looked at from afar, where the finer scan
    // has ended (minigames/arena.glsl)
    if (ar_steep > 0.0 && d < 1100.0) {
        if (LtHasMat > 0.5) {
            vec3 t = lt_tex(LT_ROCK, ar_p, dFdx(ar_p), dFdy(ar_p), 21.0);
            alb *= mix(1.0, t.x, 0.75 * ar_steep);
        }
        N = lt_bump(N, wpos, ar_h * 9.0 * ar_steep * (1.0 - smoothstep(500.0, 1100.0, d)));
    }
#endif
    // the colours of evening and night have the dusk painted in: the light
    // brings its own, so a meadow never starts out darker than one
    if (LtSoil == LT_WILD) alb = max(alb, vec3(0.020, 0.033, 0.011) * (0.7 + 0.6 * macro_n) * ((1.0 - lt_worn) * smoothstep(0.66, 0.82, N0.y) * (1.0 - smoothstep(0.65, 0.85, SunColor.b))));
#elif defined(WALL)
    if (LtHasMat > 0.5 && d < 90.0 && glass < 0.05) {
        // bricks, boards and cut stone are in the photo already; what is
        // smooth there gets its grain
        float which = mat < 0.5 ? LT_CONCRETE : abs(mat - 3.0) < 0.5 ? LT_PLASTER : abs(mat - 6.0) < 0.5 ? LT_GRAVEL : abs(mat - 7.0) < 0.5 ? LT_ROCK : -1.0;
        if (which > -0.5) {
            float k = 1.0 - d / 90.0;
            vec3 t = lt_tex(which, at, dFdx(at), dFdy(at), 1.7);
            alb *= mix(1.0, t.x, 0.6 * k);
            N = normalize(N + (along * t.y - (up > 0.5 ? vec3(0.0, 0.0, 1.0) : vec3(0.0, -1.0, 0.0)) * t.z) * (0.6 * k));
        }
        // (runs and splashes are in the old wall already)
        if (kind < 8.5) lt_wear(which > -0.5 ? which : LT_BRICK, alb, N, rough, N0, wpos, d, 0.6);
    }
#elif defined(ARENA)
    // the scans, by the kinds of minigames/arena.glsl
    if (LtHasMat > 0.5 && d < 90.0 && !AR(0.0)) {
        float which = AR(1.0) || AR(2.0) ? (ar_worn > 0.5 ? LT_SAND : LT_LAWN) : AR(3.0) ? LT_ASPHALT : AR(4.0) || AR(11.0) ? LT_GRAVEL : AR(5.0) ? LT_PLASTER : AR(6.0) ? LT_PLANKS : AR(8.0) || AR(9.0) ? LT_CONCRETE : -1.0;
        vec3 tang = ar_flat ? vec3(1.0, 0.0, 0.0) : normalize(vec3(-ar_n.z, 0.0, ar_n.x) + vec3(1e-4, 0.0, 0.0));
        float k = 1.0 - d / 90.0;
        lt_soak = AR(1.0) || AR(2.0) || AR(4.0) || AR(11.0) ? 0.78 : 0.30;
        if (which > -0.5) {
            vec3 t = lt_tex(which, ar_p, dFdx(ar_p), dFdy(ar_p), AR(3.0) ? 3.2 : 2.0);
            alb *= mix(1.0, t.x, 0.80 * k);
            N = normalize(N + (tang * t.y - (ar_flat ? vec3(0.0, 0.0, 1.0) : vec3(0.0, -1.0, 0.0)) * t.z) * (0.75 * k));
        }
        if (d < 45.0) N = lt_bump(N, wpos, ar_h * (1.0 - smoothstep(20.0, 45.0, d)));
        // turf, tracks and straw have their wear already
        float how = AR(3.0) ? 1.0 : AR(5.0) || AR(8.0) || AR(9.0) ? 1.2 : AR(6.0) ? 0.8 : AR(4.0) || AR(11.0) ? 0.7 : 0.0;
        lt_foot = ar_flat ? -1.0 : ar_up;
        if (how > 0.0) lt_wear(which, alb, N, rough, N0, wpos, d, how);
    }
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
        lit += alb * BoomCol * (1.5 / LtExpo * bk * bk * (0.35 + 0.65 * max(dot(N, normalize(bl)), 0.0)));
    }
    float f = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    f = f * f * (3.0 - 2.0 * f);
    float haze_amt = clamp(f * 0.94 + 0.06 * clamp(d / 280.0, 0.0, 1.0), 0.0, 0.96);
#ifdef GROUND
    c.a = 1.0;
#endif
    gl_FragColor = vec4(lt_view(lt_air(lit, vdir, haze_amt)), c.a);
}
