    // the old light ends here; see light.rs
    vec3 E = -V;
#ifdef FARGROUND
    sky = 1.0;
#endif
    // the open sky was worked out beforehand, finer than from above
    lt_seen = sky;
    lt_soak = 0.6;
#ifdef WEAR
#ifdef SOLID
    lt_foot = max(foot, 0.0);
    lt_wear(WEAR, c, M, rough, N, wpos, d, P2.w);
#else
    // where two materials meet, neither
    float mine = w > 0.5 ? WEAR : LT_GRAVEL;
    float how = mine == LT_WILD ? 0.6 : 1.5;
#ifndef DRY
#ifndef FLAT
    how *= 1.0 - pool;
#endif
#endif
    if (d < 130.0) lt_wear(mine, c, M, rough, N, wpos, d, WEAR == LT_GRAVEL ? how : how * min(abs(w - 0.5) * 4.0, 1.0));
#endif
#endif
#ifdef GROUND
    // the picture from the air is a little too bright for a sun this strong
#ifndef SNOWS
    c *= 0.86;
#endif
#ifdef DRY
    rough = 0.9;
#else
    rough = mix(0.9, 0.05, pool);
#endif
#endif
#if defined(FLAT)
    // far off: sun, shade and air
    float nl = max(dot(M, LtDir), 0.0) * smoothstep(0.0, 0.10, dot(N, LtDir));
    if (nl > 0.0) nl *= LtLevel < 1.5 ? lt_sun1(wpos + (N + LtDir) * (0.10 + d * 0.005)) : lt_sun(wpos, N);
    float up = 0.5 + 0.5 * M.y;
    vec3 lit = c * (LtAmb * (up * sky) + LtGnd * (1.0 - up) + LtV[21].rgb * (1.0 - sky) + LtSun * nl);
#ifdef WET
    lit += lt_sky(reflect(E, N)) * ((0.02 + 0.98 * pow(1.0 - max(V.y, 0.0), 5.0)) * pool);
#endif
#else
#ifdef GLASS
    vec3 lit = lt_shade(c, N, N, wpos, E, 0.08, 0.16, 1.0);
    // somebody works late
    lit += vec3(1.0, 0.45, 0.10) * (LtNight * step(0.5, color.b) * 0.8 / LtExpo);
#else
    vec3 lit = lt_shade(c, N, M, wpos, E, rough, 0.04, 1.0);
#ifdef DOCK_WALL
    // down in the dock hull and walls throw back the light, little of the sky does
    lit = mix(lit, dot(lit, vec3(0.3, 0.5, 0.2)) * vec3(1.16, 0.99, 0.77), 0.35 * soaked + 0.5 * bottom);
#endif
#if defined(GROUND) && !defined(DRY)
    // open water shows the sky before anything else
    if (pool > 0.0) lit += lt_sky(reflect(E, N)) * (pool * (0.05 + 0.60 * pow(1.0 - max(V.y, 0.0), 4.0)));
#endif
#endif
#endif
#ifdef LAMPS
    lit += c * lamp_light(wpos, M) * (3.4 / LtExpo);
#ifdef LANTERN
    lit = mix(lit, max(lit * 0.3, lantern(paper, max(dot(N, V), 0.0)) * (1.9 / LtExpo)), shines * min(LampsAt.w * 2.0, 1.0));
#endif
#endif
    float mist = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    mist = max((1.0 - (1.0 - mist) * (1.0 - mist)) * 0.95, 0.03 * min(d / 420.0, 1.0));
#ifdef NOON
    // by day the air is clearer and colours are fuller than on other maps
    float day = (1.0 - LtLow) * (1.0 - LtLow) * (1.0 - LtNight);
    mist = pow(mist, 1.0 + 0.45 * day);
    lit = max(mix(vec3(dot(lit, vec3(0.21, 0.72, 0.07))), lit, 1.0 + 0.06 * day), 0.0);
#endif
#if defined(MISTY) && defined(GROUND)
    // (a low sun seen across bare rock would bleach it)
    lit = min(lit, c * (LtAmb * 1.5 + LtSun * 1.15));
#endif
    lit = lt_air(lit, E, mist);
#ifdef MISTY
    // (the tops are lost in the sky behind them)
    float bank = ms_bank(wpos, d, LtTime);
    if (bank > 0.0) {
        vec3 in_it = LtSun * 0.12 + LtAmb * 0.58;
        if (wpos.y > 230.0) in_it = mix(in_it, lt_sky(E), 0.65 * smoothstep(230.0, 420.0, wpos.y));
        lit = mix(lit, in_it, bank);
    }
#endif
    gl_FragColor = vec4(lt_view(lit), 1.0);
}
