// What the surfaces of an arena look like, on top of FOG_FS (main.rs); see
// `shaders` in arena.rs. By position in metres, so nothing repeats, and only
// from the noise texture: LOW and the browser have the same. The scans and
// lt_wear come on top in light/fog.glsl.
//
// The alpha of a corner is no opacity here: 1 as new, 0 worn out.
//ROCK
    // the rock around: beds that dip a little, broken by gullies and cracks.
    // `along` runs around the middle, and back again on the other side
    float ar_steep = smoothstep(0.93, 0.80, normalize(v_nrm.xyz).y + (macro_n - 0.5) * 0.16);
    float ar_h = 0.0;
    vec2 ar_p = vec2(abs(atan(wpos.z, wpos.x)) * 480.0, wpos.y);
    if (ar_steep > 0.0 && d < 1500.0) {
        float gully = noise(vec2(ar_p.x * 0.034 + 9.0, ar_p.y * 0.007));
        float dip = wpos.y + 11.0 * noise(ar_p * vec2(0.013, 0.004)) + 4.0 * gully;
        float bed = noise(vec2(ar_p.x * 0.017, dip * 0.13));
        float block = noise(vec2(ar_p.x * 0.085 + bed * 2.0, dip * 0.31 + 4.0));
        float chip = noise(vec2(ar_p.x * 0.36, dip * 0.83 + 7.0));
        ar_h = bed * 0.42 + block * 0.33 + chip * 0.14 + gully * 0.35;
        float crack = (1.0 - smoothstep(0.0, 0.055, abs(block - 0.47))) * smoothstep(0.35, 0.65, chip + gully * 0.4);
        float tone = mix(0.60, 1.30, smoothstep(0.38, 0.88, ar_h)) * (0.93 + 0.14 * chip);
        vec3 rock = mix(vec3(0.94, 0.97, 1.03), vec3(1.10, 1.0, 0.84), smoothstep(0.35, 0.7, bed));
        vec3 face = c.rgb * rock * tone * (1.0 - 0.45 * crack);
        // what grows on the ledges, and rubble at the foot
        float ledge = smoothstep(0.60, 0.74, block * 0.5 + bed * 0.3 + (1.0 - ar_steep) * 0.6);
        face = mix(face, face * vec3(0.74, 0.92, 0.55), 0.75 * ledge);
        c.rgb = mix(c.rgb, face, ar_steep);
    }
    // soil shows between the grass
    float ar_soil = smoothstep(0.60, 0.80, noise(wpos.xz * 0.11 + 3.0) * 0.55 + noise(wpos.xz * 0.63) * 0.45) * (1.0 - ar_steep) * (1.0 - smoothstep(120.0, 260.0, d));
    c.rgb = mix(c.rgb, c.rgb * vec3(1.12, 0.94, 0.72), 0.7 * ar_soil);
//THINGS
    float ar_worn = 1.0 - color.a;
    rough = clamp(fract(v_nrm.w), 0.22, 0.95);
    vec3 ar_n = normalize(v_nrm.xyz);
    bool ar_flat = abs(ar_n.y) > 0.6;
    vec2 ar_p = ar_flat ? wpos.xz : vec2(dot(wpos.xz, normalize(vec2(-ar_n.z, ar_n.x) + 1e-4)), wpos.y);
    float ar_up = wpos.y - RtCfg.y;
    float n1 = noise(ar_p * 0.31 + 5.0);
    float n2 = noise(ar_p * 1.7);
    float n3 = d < 70.0 ? mix(noise(ar_p * 8.3), 0.5, smoothstep(40.0, 70.0, d)) : 0.5;
    float ar_mix = n1 * 0.45 + n2 * 0.35 + n3 * 0.20;
    vec3 ar_earth = vec3(0.45, 0.355, 0.245) * (0.72 + 0.34 * n2 + 0.22 * n3);
    float ar_h = 0.0;
    // 0 nothing said, 1 the turf of a pitch, 2 a line on it, 3 tarmac,
    // 4 a dirt track, 5 painted boards, 6 wood, 7 bare steel, 8 concrete,
    // 9 a kerb, 10 straw, 11 earth that thins out, 12 painted steel
    if (AR(1.0)) {
        // clumps, blades that lie this way and that, and bald places
        float bald = smoothstep(0.40, 0.60, ar_worn + (ar_mix - 0.5) * 0.85);
        float dry = smoothstep(0.12, 0.55, ar_worn + (n1 - 0.5) * 0.45);
        c.rgb *= 0.84 + 0.20 * n1 + 0.14 * n2;
        c.rgb = mix(c.rgb, vec3(0.50, 0.47, 0.22) * (0.70 + 0.5 * n2), 0.62 * dry);
        c.rgb = mix(c.rgb, ar_earth, 0.92 * bald);
        ar_h = -0.03 * bald + 0.02 * n2;
        ar_worn = bald;
    } else if (AR(2.0)) {
        // chalk goes first where people run
        float gone = smoothstep(0.42, 0.66, ar_worn * 0.8 + ar_mix * 0.62);
        c.rgb = mix(c.rgb * (0.86 + 0.18 * n2), mix(vec3(0.30, 0.43, 0.17), ar_earth, smoothstep(0.35, 0.6, ar_worn)), 0.85 * gone);
    } else if (AR(3.0)) {
        // uv: across, 1 at the edge, and metres along; worn: how tight the corner
        float side = uv.x;
        float streak = noise(vec2(side * 7.0 + 3.0, uv.y * 0.045));
        float fine = noise(vec2(side * 24.0, uv.y * 0.10 + 7.0));
        float line = side * 6.9 - 1.9 * sin(uv.y * 0.043) - 0.9 * sin(uv.y * 0.117 + 1.0);
        float pair = abs(abs(line) - 0.78);
        float mark = (1.0 - smoothstep(0.08, 0.17 + d * 0.0015, pair)) * smoothstep(0.42, 0.56, noise(vec2(uv.y * 0.052, 3.0)));
        float line2 = side * 6.9 + 1.2 * sin(uv.y * 0.061 + 2.0);
        mark = max(mark, (1.0 - smoothstep(0.07, 0.15 + d * 0.0015, abs(abs(line2) - 0.74))) * smoothstep(0.48, 0.60, noise(vec2(uv.y * 0.037, 11.0))));
        float rubber = smoothstep(0.42, 0.78, streak * 0.75 + fine * 0.25) * (1.0 - side * side * 0.6);
        c.rgb *= (0.88 + 0.24 * n1) * (0.95 + 0.10 * n3);
        c.rgb *= 1.0 - rubber * (0.16 + 0.42 * ar_worn);
        c.rgb *= 1.0 - mark * (0.30 + 0.35 * ar_worn) * (0.75 + 0.5 * fine);
        // laid again in places, a little darker, with a seam
        vec2 cell = vec2(floor(side * 1.5 + 0.5), floor(uv.y / 13.0));
        float laid = noise(cell * 7.3 + 0.5);
        vec2 e = abs(vec2(fract(side * 1.5 + 0.5), fract(uv.y / 13.0)) - 0.5) * vec2(4.6, 13.0);
        float in_ = min(1.9 - e.x, 2.0 + 3.6 * laid - e.y) + 0.05 * n3;
        if (laid > 0.62) c.rgb *= 1.0 - 0.17 * smoothstep(0.0, 0.05 + d * 0.002, in_) - 0.22 * (1.0 - smoothstep(0.02, 0.07 + d * 0.002, abs(in_)));
        // dust the wind and the cars bring to the edge
        float dust = smoothstep(0.66, 1.02, abs(side) + (n1 - 0.5) * 0.42 + (n2 - 0.5) * 0.20);
        c.rgb = mix(c.rgb, vec3(0.56, 0.53, 0.47) * (0.80 + 0.35 * n2), 0.62 * dust + 0.05);
        rough = mix(mix(0.80, 0.50, rubber), 0.92, dust);
        ar_worn = dust;
        ar_h = 0.004 * n3 - 0.008 * dust * n2;
    } else if (AR(4.0)) {
        // ruts that wander, with crumbs pushed up between them
        float side = uv.x + 0.06 * sin(uv.y * 0.09) + 0.04 * sin(uv.y * 0.23 + 1.0);
        float rut = noise(vec2(side * 6.0 + 2.0, uv.y * 0.035));
        float groove = noise(vec2(side * 15.0, uv.y * 0.07 + 4.0));
        float deep = smoothstep(0.50, 0.24, rut * 0.65 + groove * 0.35) * (1.0 - smoothstep(0.80, 1.0, abs(uv.x)));
        float tread = 0.5 + 0.5 * sin(uv.y * 21.0 + side * 40.0);
        c.rgb *= (0.86 + 0.26 * n1) * (0.90 + 0.20 * n3);
        c.rgb = mix(c.rgb, c.rgb * vec3(0.60, 0.55, 0.51), 0.85 * deep);
        c.rgb *= 1.0 - 0.14 * deep * tread * (1.0 - smoothstep(8.0, 26.0, d));
        // loose and paler where nobody drives, darker where it is damp
        float loose = smoothstep(0.62, 1.0, abs(uv.x) + (n2 - 0.5) * 0.35);
        c.rgb = mix(c.rgb, c.rgb * vec3(1.16, 1.13, 1.08), loose);
        c.rgb *= 1.0 - 0.16 * smoothstep(0.55, 0.78, n1);
        // stones
        float stone = smoothstep(0.80, 0.88, noise(ar_p * 3.1 + 40.0) * 0.72 + n3 * 0.33) * (0.35 + 0.65 * loose) * (1.0 - smoothstep(30.0, 60.0, d));
        c.rgb = mix(c.rgb, vec3(0.62, 0.55, 0.47) * (0.7 + 0.5 * n3), 0.75 * stone);
        ar_h = -0.10 * deep + 0.03 * n2 + 0.05 * stone + 0.02 * loose * n3;
        ar_worn = loose;
    } else if (AR(5.0) || AR(12.0)) {
        // paint: scuffed, chipped to what is below, streaks from the rain
        float run = ar_flat ? n1 : noise(vec2(ar_p.x * 3.3, ar_p.y * 0.35 + 2.0));
        float n4 = d < 40.0 ? noise(ar_p * 23.0) : 0.5;
        float chip = smoothstep(0.74, 0.79, n2 * 0.26 + n3 * 0.42 + n4 * 0.32 + 0.09 * (1.0 - smoothstep(0.0, 0.5, ar_up))) * (1.0 - smoothstep(25.0, 40.0, d));
        vec3 below = AR(12.0) ? mix(vec3(0.40, 0.23, 0.13), vec3(0.24, 0.17, 0.13), n3) : vec3(0.52, 0.50, 0.46);
        c.rgb *= 0.92 + 0.12 * n1;
        c.rgb = mix(c.rgb, vec3(dot(c.rgb, vec3(0.33))) * vec3(0.98, 0.95, 0.88), 0.10 + 0.14 * n1);
        c.rgb *= 1.0 - 0.24 * smoothstep(0.50, 0.85, run);
        c.rgb = mix(c.rgb, below, 0.75 * chip);
        rough = mix(rough, 0.88, chip);
        ar_h = -0.004 * chip;
    } else if (AR(6.0)) {
        // boards go grey in the sun and green in the wet
        c.rgb = mix(c.rgb, vec3(dot(c.rgb, vec3(0.33, 0.5, 0.17))) * vec3(1.05, 1.02, 0.96), 0.30 + 0.35 * n1);
        c.rgb *= 0.84 + 0.30 * n2;
        c.rgb = mix(c.rgb, c.rgb * vec3(0.72, 0.84, 0.56), 0.6 * smoothstep(0.52, 0.75, n1) * (1.0 - smoothstep(0.2, 1.1, ar_up)));
    } else if (AR(7.0)) {
        // galvanised: dull flakes, and rust where water stands
        float rust = smoothstep(0.62, 0.78, n2 * 0.55 + n3 * 0.30 + 0.30 * (1.0 - smoothstep(0.0, 0.9, ar_up)) + 0.10 * n1);
        c.rgb *= 0.80 + 0.24 * n2 + 0.10 * n3;
        c.rgb = mix(c.rgb, mix(vec3(0.46, 0.26, 0.14), vec3(0.27, 0.17, 0.12), n3), 0.85 * rust);
        rough = mix(rough, 0.9, rust);
        ar_h = 0.003 * rust;
    } else if (AR(8.0)) {
        float run = ar_flat ? n1 : noise(vec2(ar_p.x * 2.1, ar_p.y * 0.30));
        c.rgb *= (0.86 + 0.24 * n1) * (1.0 - 0.28 * smoothstep(0.48, 0.80, run));
        c.rgb *= 1.0 - 0.10 * smoothstep(0.55, 0.8, n3);
    } else if (AR(9.0)) {
        // tyres take the paint off and leave their own black
        float gone = smoothstep(0.52, 0.70, ar_mix + 0.10);
        float black = smoothstep(0.46, 0.72, noise(ar_p * vec2(0.9, 0.9) + 21.0) * 0.6 + n3 * 0.4);
        c.rgb = mix(c.rgb * (0.88 + 0.16 * n2), vec3(0.50, 0.49, 0.47) * (0.8 + 0.3 * n3), 0.80 * gone);
        c.rgb *= 1.0 - 0.52 * black;
        c.rgb = mix(c.rgb, vec3(0.55, 0.52, 0.45), 0.22 * smoothstep(0.45, 0.7, n1));
        ar_h = -0.004 * gone;
    } else if (AR(10.0)) {
        c.rgb *= 0.74 + 0.26 * n2 + 0.26 * n3;
        c.rgb = mix(c.rgb, c.rgb * vec3(0.70, 0.66, 0.60), smoothstep(0.45, 0.70, n1));
    } else if (AR(11.0)) {
        // here the alpha is how much of it is left, and the edge is ragged
        float left = 0.88 * smoothstep(0.30, 0.74, color.a * 1.05 + (ar_mix - 0.5) * 1.25 - 0.06);
        float grit = smoothstep(0.72, 0.84, n3 * 0.7 + n2 * 0.36);
        c.rgb *= (0.76 + 0.30 * n1) * (0.80 + 0.40 * n3);
        c.rgb = mix(c.rgb, c.rgb * vec3(0.66, 0.62, 0.58), smoothstep(0.55, 0.75, n2 * 0.5 + n1 * 0.5));
        c.rgb = mix(c.rgb, c.rgb * 1.4 + 0.05, 0.6 * grit);
#ifndef LT_AGE
        // (the simple light has more blue in its shade)
        c.rgb *= vec3(0.86, 0.77, 0.66);
#endif
        ar_alpha = left * smoothstep(0.02, 0.20, color.a);
        ar_h = 0.02 * n2 + 0.02 * grit;
    }
    // what stands on the ground is splashed from it
    if (!ar_flat && !AR(0.0)) {
        float foot = 1.0 - smoothstep(0.02, 0.16 + 0.55 * n1 + 0.22 * n3, ar_up);
        c.rgb = mix(c.rgb, ar_earth * 0.92, 0.62 * foot);
        rough = mix(rough, 0.92, foot);
    }
    c.a = ar_alpha;
