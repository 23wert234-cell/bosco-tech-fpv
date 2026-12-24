    // the old light ends here; see light.rs
    float sky = (Cfg.x > 2.5 && Cfg.x < 3.5) ? 0.24 + 0.76 * color.r : (Cfg.x > 1.5 && Cfg.x < 2.5) ? 0.32 + 0.68 * color.r : color.r;
    vec3 alb = lt_lin(clamp(c, 0.0, 1.0));
    if (Cfg.x > 2.5 && Cfg.x < 3.5) lt_reach = 0.60;
    // ---- the ruin of Ruedersdorf: slabs, trodden earth, roads nobody mends
    float lt_floor = 0.0;
    float lt_side = 0.0;
    const vec3 LT_EARTH = vec3(0.150, 0.110, 0.068);
    if (Cfg.x > 2.5 && Cfg.x < 3.5) {
        if (mat < 0.5) {
            lt_floor = smoothstep(0.35, 0.65, color.a + (mid.y - 0.5) * 0.35) * smoothstep(0.10, 0.35, color.b) * step(3.0, wpos.y);
            // beside roads the soil shows, not the rock below it
            lt_side = smoothstep(0.42, 0.10, color.b + (fine.y - 0.5) * 0.25) * (1.0 - smoothstep(0.35, 0.65, color.a)) * smoothstep(0.75, 0.9, N.y);
            alb = mix(alb, LT_EARTH * (0.8 + 0.5 * fine.z), 0.85 * lt_side);
            // rubble white with dust, but not like snow
            alb = mix(alb, LT_EARTH * 1.7, 0.6 * smoothstep(0.40, 0.12, color.b) * (1.0 - lt_side) * step(3.0, wpos.y));
            lt_edge = max(lt_side, 1.0 - abs(2.0 * lt_floor - 1.0));
        }
    }
    // a road: how far in from its edge, in metres
    float lt_in = mat > 2.5 && mat < 3.5 && A.y > 0.7 && color.b < 0.985 && color.b > 0.03 ? color.a * color.b * 8.0 : 1e3;
    if (lt_in < 1e2 && Cfg.x > 2.5 && Cfg.x < 3.5) {
        // earth and weeds creep in from both sides
        float in_ = lt_in - 0.9 * fine.x - 0.5 * mid.w + 0.25 * (fine.w - 0.5);
        lt_side = 1.0 - smoothstep(-0.12, 0.30, in_);
        vec3 weeds = mix(LT_EARTH, vec3(0.075, 0.095, 0.026), smoothstep(0.45, 0.65, fine.z));
        alb = mix(alb, weeds * (0.8 + 0.4 * fine.y), 0.92 * lt_side);
        // and dirt lies on the rest
        alb = mix(alb, LT_EARTH * 1.5, 0.60 * smoothstep(0.40, 0.75, mid.x * 0.6 + fine.y * 0.4) * (1.0 - 0.4 * smoothstep(0.5, 2.5, lt_in)));
        alb *= 0.86;
    }
    // ---- Paris: no slab is like the next, sand is carried onto the paving
    if (Cfg.x > 4.5 && mat < 0.5 && lt_m.r >= 0.0 && d < 70.0) {
        float paved = (1.0 - max(max(lt_m.a, lt_m.b), lt_m.r)) * step(flat_, 0.9);
        float near = (1.0 - smoothstep(25.0, 60.0, d)) * (Cfg.x > 5.5 ? 0.6 : 1.0);
        vec2 cell = floor(lt_slab);
        float one = nz(cell * vec2(0.137, 0.371)).x;
        // (seen from afar single slabs would flicker)
        alb *= 1.0 + paved * (1.0 - smoothstep(12.0, 38.0, d)) * (Cfg.x > 5.5 ? 0.22 : 0.60) * (one - 0.5);
        alb *= mix(vec3(1.0), Cfg.x > 5.5 ? vec3(0.76, 0.78, 0.80) : vec3(1.04, 1.0, 0.92), paved);
        vec4 around = textureLod(Map, wpos.xz / 1728.0 + 0.5, 2.0);
        alb = mix(alb, vec3(0.40, 0.31, 0.19), near * (paved + lt_m.r) * min(around.b * 1.3, 0.7) * smoothstep(0.35, 0.70, fine.x * 0.5 + mid.y * 0.5));
        lt_edge = min((around.r + around.g + around.b) * 1.5, 1.0);
        // where lawn and path meet neither wins
        float seam = 1.0 - abs(2.0 * lt_m.a - 1.0);
        alb = mix(alb, vec3(0.20, 0.145, 0.082) * (0.7 + 0.6 * fine.z), 0.75 * near * seam * smoothstep(0.30, 0.55, fine.y));
    }
    // ---- Santa Monica: plates of concrete, sand on them near the beds
    bool lt_sm = Cfg.x > 5.5;
    // the ocean keeps the blue one sees from the campus
    if (lt_sm && mat < 0.5 && veil < 0.3) alb *= vec3(1.3, 1.8, 2.1);
    // the default step far away: thousands of small triangles, so no more than
    // sun, shade and air. Nothing else of it can be made out from here
    if (LtLevel < 1.5 && d > (mat < 0.5 ? 34.0 : 45.0) * lt_reach && gloss < 0.2 && glow <= 0.0 && Cfg.x > 2.5 && Cfg.y < 0.5) {
        // (the same colours as below)
        if (mat < 0.5 && Cfg.x < 4.5 && lt_m.r + lt_m.g < 0.5) {
            if (c.g > c.r * 0.98) alb *= LtLawn;
            if (lt_round < 31.0) alb *= 1.35;
            else if (lt_round > 39.8 && lt_m.b < 0.5 && lt_m.a > 0.5) alb = mix(alb, lt_lin(vec3(0.300, 0.325, 0.152)) * LtLawn, 0.45);
        }
        float nl = max(dot(N, LtDir), 0.0);
        float sun = nl > 0.0 ? nl * smoothstep(0.0, 0.10, nl) * lt_sun1(wpos + (N + LtDir) * (0.10 + d * 0.005)) : 0.0;
        vec3 lit = alb * (LtAmb * (0.5 + 0.5 * N.y) * (0.2 + 0.8 * sky) + LtGnd * (0.5 - 0.5 * N.y) + LtSun * (sun + 0.02));
        if (Cfg.x < 3.5) lit += alb * LtV[21].rgb * (1.0 - sky);
        float k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
        k = max((1.0 - pow(1.0 - k, 2.2)) * 0.96 * veil, 0.05 * min(d / 420.0, 1.0));
        gl_FragColor = vec4(lt_view(lt_air(lit, vdir, k)), 1.0);
        return;
    }
    float rough = gloss > 0.0 ? mix(0.60, 0.07, clamp(gloss * 1.35, 0.0, 1.0)) : 0.85;
    // scanned materials
    // the painted relief is coarse; a low sun would turn it into spots
    M = normalize(mix(N, M, 0.25 + 0.35 * clamp(LtDir.y * 1.5, 0.0, 1.0)));
    float which = -1.0;
    if (LtHasMat > 0.5 && gloss < 0.2 && (flat_ < 0.5 || lt_sm && flat_ < 0.95)) {
        float wide = 2.0;
        // far away a scan is one colour; the default step stops asking there
        float seen = LtLevel < 1.5 ? (mat < 0.5 ? 1.0 - smoothstep(34.0 * 0.55, 34.0, d / lt_reach) : 1.0 - smoothstep(26.0, 45.0, d / lt_reach)) : 1.0;
        // how much of its brightness and of its relief
        vec2 k = vec2(1.0, 1.0);
        bool lies = A.y > 0.7;
        vec3 along = lies ? vec3(1.0, 0.0, 0.0) : normalize(vec3(-N.z, 0.0, N.x) + vec3(1e-5, 0.0, 0.0));
        vec2 p = lies ? wpos.xz : vec2(dot(wpos, along), -wpos.y);
        if (mat < 0.5) {
            if (Cfg.x > 3.5 && Cfg.x < 4.5) {
                which = LT_LAWN; wide = 1.7; k = vec2(0.9, 0.9);
                vec3 soil = alb;
                if (c.g > c.r * 0.98) alb *= LtLawn;
                vec4 m = lt_m;
                if (m.r >= 0.0) {
                    // two metres around: is there a path?
                    if (d < 45.0) lt_edge = min(dot(textureLod(Map, wpos.xz / 512.0 + 0.5, 3.0).rg, vec2(1.0)) * 2.0, 1.0);
                    float round = lt_round;
                    if (round < 31.0) { which = LT_LAWN; wide = 0.62; k = vec2(0.75, 0.6); alb *= 1.35; }
                    else if (round < 39.8) { which = LT_SAND; wide = 5.0; k = vec2(0.6, 0.7); }
                    else if (m.r > 0.5) { which = LT_ASPHALT; wide = 3.2; k = vec2(1.0, 0.9); rough = 0.78; alb = soil; }
                    else if (m.g > 0.5) { alb = soil; which = LT_CONCRETE; wide = 2.6; k = vec2(0.55, 0.45); rough = 0.74; }
                    else if (m.b > 0.5) { which = LT_SAND; wide = 5.0; k = vec2(0.9, 0.9); }
                    else if (m.a < 0.5) { which = LT_WILD; wide = 2.2; }
                    // a kept lawn: fewer blotches than painted
                    else alb = mix(alb, lt_lin(vec3(0.300, 0.325, 0.152)) * LtLawn, 0.45);
                }
            } else if (Cfg.x > 4.5) {
                vec4 m = lt_m;
                if (lt_round < 31.0) { which = LT_LAWN; wide = 0.62; k = vec2(0.6, 0.5); }
                else if (lt_round < 39.8) { which = LT_SAND; wide = 5.0; k = vec2(0.6, 0.7); }
                else if (lt_sm && m.b > 0.5) { which = LT_WILD; wide = 1.9; k = vec2(1.2, 1.2); }
                else if (lt_sm && m.g > 0.5) { which = LT_CONCRETE; wide = 2.6; k = vec2(0.7, 0.6); rough = 0.74; }
                else if (m.a > 0.5) { which = LT_LAWN; wide = 1.8; k = vec2(1.2, 1.2); }
                else if (m.r > 0.5) { which = LT_ASPHALT; wide = 3.2; k = vec2(0.9, 0.8); rough = 0.75; }
                else if (m.b > 0.5) { which = LT_GRAVEL; wide = 2.6; k = vec2(0.40, 0.7); }
                else { which = LT_CONCRETE; wide = 2.4; k = vec2(0.8, 0.7); rough = 0.72; }
            } else if (!lies) {
                which = LT_ROCK; wide = 6.0; k = vec2(0.9, 1.0);
            } else if (Cfg.x > 2.5 && lt_floor > 0.5) {
                which = LT_CONCRETE; wide = 2.8; k = vec2(1.1, 1.0); rough = 0.8;
            } else if (Cfg.x > 2.5 && lt_side > 0.5) {
                which = LT_GRAVEL; wide = 2.2; k = vec2(0.9, 1.0);
            } else if (color.a > 0.5) {
                which = LT_GRAVEL; wide = 3.0;
            } else if (color.b > 0.35 && !(Cfg.x > 1.5 && Cfg.x < 2.5)) {
                which = LT_WILD; wide = 2.4; k = vec2(1.25, 1.2);
            } else {
                which = LT_ROCK; wide = 4.0; k = vec2(0.8, 0.9);
            }
        } else if (mat < 1.5) {
            which = LT_CONCRETE; wide = 1.9; k = vec2(0.6, 0.8);
        } else if (mat < 2.5) {
            which = LT_ROCK; wide = 3.4; k = vec2(0.35, 0.45);
        } else if (mat < 3.5) {
            // hedges and creepers are painted green: leaves
            if (c.g > c.r * 1.12 && c.g > c.b * 1.25) { which = LT_WILD; wide = 1.1; k = vec2(1.5, 1.6); rough = 0.9; alb *= mix(0.30, 1.0, smoothstep(50.0, 140.0, d)); }
            // stems of the big trees
            else if (c.r > c.b * 1.6 && c.r < 0.40 && c.g > c.r * 0.70) { which = LT_BARK; wide = 1.1; k = vec2(1.0, 1.5); }
            else if (lt_side > 0.5) { which = LT_WILD; wide = 1.6; k = vec2(1.3, 1.3); rough = 0.95; }
            else if (lt_in < 1e2 && Cfg.x > 2.5 && Cfg.x < 3.5) {
                bool tar = c.r < 0.42;
                which = tar ? LT_ASPHALT : LT_CONCRETE; wide = tar ? 3.2 : 2.6; k = vec2(1.1, 1.0); rough = 0.8;
            }
            else if (lies) { which = LT_GRAVEL; wide = 2.2; k = vec2(0.35, 0.35); }
            else { which = LT_PLASTER; k = vec2(0.8, 1.0); }
        } else if (mat < 4.5) {
            which = LT_PLASTER; k = vec2(1.0, 0.9);
        } else if (mat > 5.5 && mat < 6.5) {
            which = LT_TILES; wide = 2.5; k = vec2(0.6, 0.5);
        } else if (mat > 6.5 && mat < 7.5) {
            which = lt_brick > 0.5 ? LT_BRICK : LT_PLASTER;
            wide = lt_brick > 0.5 ? 1.0 : 2.4;
            k = vec2(1.0, lt_brick > 0.5 ? 1.5 : 1.6);
        } else if (mat > 9.5 && mat < 11.5) {
            which = LT_CONCRETE; wide = 2.8; k = vec2(0.9, 1.0);
            if (mat > 10.5) {
                // plaster is a finger thick: its broken edge throws a shade
                which = lt_brick > 0.5 ? LT_BRICK : LT_PLASTER;
                wide = lt_brick > 0.5 ? 1.0 : 2.4;
                k = vec2(1.0, 1.6);
                alb *= 1.0 - 0.55 * smoothstep(0.400, 0.432, lt_coat) * lt_brick;
                alb *= 1.0 + 0.25 * (1.0 - smoothstep(0.434, 0.446, lt_coat)) * (1.0 - lt_brick);
            }
        } else if (mat > 12.5 && mat < 13.5) {
            which = LT_PLASTER; wide = 2.2; k = vec2(1.0, 1.0);
            // cut stone: courses of 46 cm, blocks of a pace, none quite like the next
            float style = floor(mod(floor(uv.x + 0.5), 64.0) / 8.0);
            if (lt_sm) {
                float tone = mod(floor(uv.x + 0.5), 8.0);
                // bare concrete, metal and stone in place of plaster
                if (style > 6.5 || style > 4.5 && style < 5.5 || style > 2.5 && style < 3.5 && tone > 1.5 && tone < 2.5) { which = LT_CONCRETE; wide = 2.8; k = vec2(0.9, 1.0); }
                else k = vec2(1.0, 1.5);
            } else if (d < 45.0 && (style < 0.5 || style > 2.5 && style < 3.5) && dot(c, vec3(0.33)) > 0.30) {
                vec2 q = vec2(p.x / 0.92, uv.y / 0.46);
                q.x += 0.5 * mod(floor(q.y), 2.0);
                vec2 e = (0.5 - abs(fract(q) - 0.5)) * vec2(0.92, 0.46);
                float w = 0.008 + d * 0.0010;
                float fade = 1.0 - smoothstep(18.0, 45.0, d);
                float one = nz(floor(q) * vec2(0.137, 0.371) + 0.11).y;
                alb *= 1.0 + fade * (0.36 * (one - 0.5) - 0.32 * (1.0 - smoothstep(w, w * 2.0, min(e.x, e.y))));
            }
        } else if (Cfg.x > 4.5 && mat > 13.5 && mat < 14.5) {
            which = LT_CONCRETE; wide = 3.0; k = vec2(0.6, 0.3);
        }
        if (which >= 0.0 && seen > 0.0) {
            k *= seen;
            vec2 dx = dFdx(p);
            vec2 dy = dFdy(p);
            vec3 t = lies ? lt_tex2(which, p, dx, dy, wide, mid.z * 0.6 + big.y * 0.4) : lt_tex(which, p, dx, dy, wide);
            vec3 brick = alb * mix(1.0, t.x, k.x);
            if (which == LT_BRICK) brick = mix(mix(brick, vec3(dot(brick, vec3(0.33))), 0.22), vec3(0.30, 0.26, 0.22), smoothstep(1.55, 2.0, t.x));
            alb = min(brick, 0.95);
            // its relief is finer than the painted one
            if (LtLevel < 1.5) M = N;
            M = normalize(M + (along * t.y - (lies ? vec3(0.0, 0.0, 1.0) : vec3(0.0, -1.0, 0.0)) * t.z) * (k.y * 0.9));
        }
    }
    if (gloss < 0.2 && mat < 14.5 && !(mat > 7.5 && mat < 9.5)) {
        float kind = which;
        float how = Cfg.x > 2.5 && Cfg.x < 3.5 ? 2.0 : Cfg.x > 5.5 ? 1.3 : Cfg.x > 4.5 ? 1.5 : 1.0;
        // (floors in the halls: the painted moss is enough)
        if (mat > 9.5 && mat < 10.5 && A.y > 0.7) how = 0.8;
        // earth does not stick to a painted post
        if (mat > 2.5 && mat < 3.5 && !(A.y > 0.7) && Cfg.x > 4.5 && c.g < 0.30) how = 0.25;
        if (mat < 0.5 && Cfg.x > 3.5 && Cfg.x < 4.5) {
            // the sports field is cared for
            if (lt_round < 39.8) how = 0.0;
        }
        if (lt_sm && mat < 0.5 && lt_round < 39.8) how = lt_round < 31.0 ? 0.0 : 0.6;
        if (mat > 9.5 && mat < 11.5 && A.y < 0.4) lt_foot = max(uv.y, 0.0);
        if (mat > 6.5 && mat < 7.5) lt_foot = uv.y - floor(uv.y / 100.0 + 0.01) * 100.0;
        else if (mat > 12.5 && mat < 13.5 || mat > 3.5 && mat < 4.5) lt_foot = max(uv.y, 0.0);
        if (kind == LT_BARK || mat > 2.5 && mat < 3.5 && c.g > c.r * 1.12 && c.g > c.b * 1.25) how = 0.0;
        if (kind > 3.5 && kind < 8.5) lt_soak = 0.78;
        if (kind >= 0.0) lt_wear(kind, alb, M, rough, N, wpos, d, how);
    }
    // a pane shows little of its own colour and much of what is around
    float glass = smoothstep(0.60, 0.68, gloss);
    alb *= 1.0 - 0.62 * glass;
    vec3 lit = lt_shade(alb, N, mix(M, N, glass * 0.85), wpos, vdir, rough, gloss > 0.0 ? mix(0.05, 0.13, glass) : 0.03, sky);
    // sunlit rock and sand around a narrow place light it too
    vec3 bounce = (Cfg.x < 0.5) ? vec3(0.07, 0.07, 0.06) : (Cfg.x < 1.5) ? vec3(0.13, 0.12, 0.10) : (Cfg.x < 2.5) ? vec3(0.62, 0.26, 0.13) : (Cfg.x < 3.5) ? vec3(0.12, 0.11, 0.08) : vec3(0.10, 0.085, 0.065);
    vec3 lamp = bounce * LtSun * (0.26 * (0.35 + 0.65 * sky) * (1.0 - 0.5 * M.y));
    // candles in the canyon at night, lamps in the tunnel
    if (Cfg.x > 1.5 && Cfg.x < 2.5) lamp += vec3(0.060, 0.022, 0.006) * (Cfg.y * smoothstep(0.62, 0.25, color.r));
    if (Cfg.x < 0.5 && mat > 0.5 && mat < 1.5) lamp += vec3(0.30, 0.20, 0.10) * (smoothstep(0.32, 0.18, sky) * 0.8 / LtExpo);
    if (Cfg.x > 2.5 && Cfg.x < 3.5) lamp += vec3(0.020, 0.013, 0.006) * (Cfg.y * smoothstep(0.75, 0.35, color.r));
    if (Cfg.x > 4.5 && Cfg.y > 0.5) {
        // street lamps from below, and warm floodlight on the tower
        float street = exp(-max(wpos.y - 1.0, 0.0) * 0.10) * step(d, 1e4);
        if (mat < 0.5) lamp += vec3(0.050, 0.030, 0.012) * (0.25 + 0.75 * smoothstep(0.1, 0.8, texture2D(Map, wpos.xz / 1728.0 + 0.5).r)) * step(max(abs(wpos.x), abs(wpos.z)), 864.0);
        else if (mat > 12.5 && mat < 13.5) lamp += vec3(0.055, 0.028, 0.008) * street;
        else if (mat > 14.5) lamp += vec3(0.46, 0.25, 0.085) * (0.35 + 0.65 * abs(dot(N, normalize(vec3(0.5, -0.6, 0.62))))) * (0.80 + 0.35 * exp(-abs(wpos.y - 58.0) * 0.03));
    }
    lit += alb * lamp;
    lit = mix(lit, vec3(1.0, 0.50, 0.16) * (1.0 / LtExpo), glow);
    // air: thin near by, a veil over kilometres
    float k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    k = 1.0 - pow(1.0 - k, 2.2);
    if (FogRange.x < 0.0) k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    k = max(k * 0.96 * veil, 0.05 * clamp(d / 420.0, 0.0, 1.0));
    gl_FragColor = vec4(lt_view(lt_air(lit, vdir, k)), 1.0);
}
