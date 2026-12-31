    vec3 rd = normalize(v_dir);
    vec3 sky = lt_sky(rd);
    if (rd.y < 0.0) sky = mix(sky, LtGnd * 0.5 + sky * 0.5, smoothstep(0.0, -0.22, rd.y));
    float night = step(0.5, SkyCfg.x);
    float cos_p = max(dot(rd, LtDir), 0.0);
    float cover = 0.0;
    if (rd.y > 0.015) {
        // sheets of cloud: lit from above, thin rims shine toward the sun
        vec2 cuv = (rd.xz / (rd.y + 0.14)) * 0.65 + vec2(SkyCfg.y * 0.0045, SkyCfg.y * 0.0018);
        float c1 = sky_fbm(cuv);
        // over the fjord the clouds seldom part
        float shut = step(1.5, LtV[21].w);
        c1 += 0.33 * shut;
        if (c1 > 0.34) {
            float c2 = sky_fbm(cuv * 2.4 - vec2(SkyCfg.y * 0.003, 0.0));
            float cov = smoothstep(0.49, 0.78, c1 * 0.75 + c2 * 0.25);
            float shade = smoothstep(0.42, 0.80, c2);
            float rim = pow(cos_p, 12.0) * (1.0 - cov);
            vec3 col = LtSun * (0.20 + 0.16 * (1.0 - shade) + 0.9 * rim) + LtAmb * 0.75;
            cover = cov * smoothstep(0.015, 0.18, rd.y) * mix(0.72 + 0.25 * shut, 0.30 + 0.25 * shut, night);
            // (only looked at where it counts)
            if (shut > 0.5) col = (LtSun * (0.10 + 0.15 * (1.0 - shade) + 0.5 * rim) + LtAmb * 0.62) * mix(1.0, 0.70 + 0.55 * sky_fbm(cuv * 0.8 + 4.0), 1.0 - night);
            sky = mix(sky, col, cover);
        }
    }
    // the disc is half a degree wide and burns out; light spreads around it
    float a = length(cross(rd, LtDir)) + step(dot(rd, LtDir), 0.0) * 2.0;
    float vis = smoothstep(-0.025, 0.035, rd.y) * (1.0 - 0.9 * cover);
    if (night < 0.5) {
        sky += LtSun * vis * (30.0 * (1.0 - smoothstep(0.0046, 0.0066, a)) + 1.5 * exp(-a * 60.0) + 0.30 * exp(-a * 14.0));
    } else {
        sky += vec3(0.84, 0.90, 1.0) * vis * (0.55 * (1.0 - smoothstep(0.0075, 0.0100, a)) + 0.030 * exp(-a * 28.0));
        if (rd.y > 0.04) {
            vec2 sp = floor((rd.xz / (rd.y + 0.35)) * 165.0);
            float h = sky_hash(sp);
            float star = step(0.9955, h) * smoothstep(0.04, 0.32, rd.y) * (1.0 - cover);
            sky += vec3(0.82, 0.88, 1.0) * (star * (0.65 + 0.35 * sin(SkyCfg.y * 2.3 + h * 40.0)) * 0.05);
        }
    }
    // half a step of noise, or a clear sky shows bands
    float dither = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    gl_FragColor = vec4(lt_view(sky) + dither / 255.0, 1.0);
}
