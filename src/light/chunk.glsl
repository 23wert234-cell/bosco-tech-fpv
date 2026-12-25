// The one lighting model of every surface out of doors, see light.rs.
// Colours are linear in here; lt_view turns them into those of the screen.
uniform vec4 LtV[22];
uniform sampler2DShadow LtShadow;
uniform sampler2D LtEnv;
uniform sampler2DArray LtMat;
#define LtLevel LtV[0].x
#define LtNight LtV[0].y
#define LtTime LtV[0].z
#define LtExpo LtV[0].w
#define LtSun LtV[1].rgb
#define LtCap LtV[1].w
#define LtZen LtV[2].rgb
#define LtWet LtV[2].w
#define LtHaze LtV[3].rgb
#define LtMie LtV[3].w
#define LtGnd LtV[4].rgb
#define LtLow LtV[4].w
#define LtAmb LtV[5].rgb
// watered lawns: the sun shines through the blades as well
#define LtLawn mix(vec3(1.0), vec3(0.97, 1.03, 0.72), LtV[5].w)
#define LtDir LtV[8].xyz
#define LtHasMat LtV[13].z
#define LtHasEnv LtV[13].w
#define LtEye LtV[20].xyz
#define LtSoil LtV[20].w

vec3 lt_lin(vec3 c) { return c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878); }

// exposure, a filmic curve, the screen's gamma
vec3 lt_view(vec3 x) {
    if (LtCap > 0.5) return sqrt(clamp(x * 0.25, 0.0, 1.0));
    x = max(x, 0.0) * LtExpo;
    // straight through the middle, so measured colours stay, and a long shoulder
    x = 1.0 - exp(-x * (1.05 + 0.70 * x));
    return mix(1.055 * pow(x, vec3(1.0 / 2.4)) - 0.055, x * 12.92, step(x, vec3(0.0031308)));
}

vec3 lt_sky(vec3 r) {
    float y = clamp(r.y, 0.0, 1.0);
    // a low sun warms its own side of the horizon, the other turns blue grey
    float side = 0.5 + 0.5 * dot(r.xz, LtDir.xz) / max(length(r.xz) * length(LtDir.xz), 0.001);
    vec3 low = mix(LtHaze, mix(vec3(dot(LtHaze, vec3(0.21, 0.72, 0.07))), LtZen, 0.6), LtLow * (1.0 - side) * (1.0 - side * 0.5));
    // red stays by the horizon and turns pale, not purple, on its way to blue
    float t = 1.0 - pow(1.0 - y, 3.2 + 2.6 * LtLow);
    vec3 c = mix(low, LtZen, t);
    float pale = LtLow * smoothstep(0.0, 0.45, t) * (1.0 - t);
    c = mix(c, vec3(dot(c, vec3(0.25, 0.65, 0.10))) * vec3(1.12, 1.0, 0.86), min(pale * 1.5, 0.8));
    float s = max(dot(r, LtDir), 0.0);
    float s2 = s * s;
    float s8 = s2 * s2 * s2 * s2;
    float s64 = s8 * s8;
    s64 *= s64; s64 *= s64;
    return c + LtSun * LtMie * (0.05 * s8 * (0.4 + 0.6 * (1.0 - y)) + 0.16 * s64);
}

// shadow of one picture: four of them share the texture
float lt_tap(vec3 p) { return textureLod(LtShadow, p, 0.0); }
float lt_cas(vec4 c, vec2 tile, vec3 q, float wide) {
    vec3 p = vec3((q.xy - c.yz) * c.x * 0.25 + 0.25 + tile, q.z);
    float t = LtV[6].w;
    float r = t * wide;
    // further away the soft edge is smaller than a dot of the screen
    if (LtLevel < 1.5 && wide < 0.9) return lt_tap(p);
    if (LtLevel < 1.5 && wide < 1.1) return 0.5 * (lt_tap(p + vec3(-r, -r * 0.4, 0.0) * 0.6) + lt_tap(p + vec3(r, r * 0.4, 0.0) * 0.6));
    float s = lt_tap(p + vec3(-r, -r * 0.4, 0.0)) + lt_tap(p + vec3(r * 0.4, -r, 0.0)) + lt_tap(p + vec3(r, r * 0.4, 0.0)) + lt_tap(p + vec3(-r * 0.4, r, 0.0));
    if (LtLevel < 1.5) return s * 0.25;
    s += lt_tap(p);
    if (LtLevel < 2.5) return s * 0.2;
    float w = r * 1.9;
    s += lt_tap(p + vec3(-w, -w * 0.2, 0.0)) + lt_tap(p + vec3(w * 0.2, -w, 0.0)) + lt_tap(p + vec3(w, w * 0.2, 0.0)) + lt_tap(p + vec3(-w * 0.2, w, 0.0));
    return s / 9.0;
}
// what flies: round, and softer the further it is from its shadow
float lt_flyers(vec3 P) {
    float s = 1.0;
    for (int i = 14; i < 20; i++) {
        vec4 b = LtV[i];
        if (b.w <= 0.0) break;
        vec3 to = b.xyz - P;
        float along = dot(to, LtDir);
        if (along > b.w * 0.8 && along < 90.0) {
            float pen = 0.02 + along * 0.0093;
            float perp = length(to - LtDir * along);
            float k = b.w * b.w / ((b.w + pen) * (b.w + pen));
            s *= 1.0 - 0.80 * k * (1.0 - smoothstep(max(b.w - pen, 0.0), b.w + pen, perp));
        }
    }
    return s;
}
// 0 in the shade, 1 in the sun
float lt_sun(vec3 P, vec3 N) {
    float slope = 1.0 - clamp(dot(N, LtDir), 0.0, 1.0);
    vec3 R = LtV[6].xyz;
    vec3 U = LtV[7].xyz;
    float px = LtV[7].w;
    vec3 off = N * (0.6 + 2.2 * slope) + LtDir * 0.8;
    float s = 1.0;
    float zs = LtV[8].w;
    vec2 q = vec2(dot(P, R), dot(P, U));
    vec2 e0 = abs(q - LtV[9].yz) * LtV[9].x;
    vec2 e1 = abs(q - LtV[10].yz) * LtV[10].x;
    float k0 = smoothstep(0.86, 0.96, max(e0.x, e0.y));
    float k1 = smoothstep(0.90, 0.97, max(e1.x, e1.y));
#define LT_Q(c) (P + off * (px / (c).x))
#define LT_AT(p, c) vec3(dot(p, R), dot(p, U), (c).w - dot(p, LtDir) * zs)
    if (k0 < 1.0) {
        vec3 p = LT_Q(LtV[9]);
        s = lt_cas(LtV[9], vec2(0.0), LT_AT(p, LtV[9]), 1.3);
    }
    if (k0 > 0.0) {
        float f = 1.0;
        if (k1 < 1.0) {
            vec3 p = LT_Q(LtV[10]);
            f = lt_cas(LtV[10], vec2(0.5, 0.0), LT_AT(p, LtV[10]), 1.0);
        }
        if (k1 > 0.0) {
            vec2 e2 = abs(q - LtV[11].yz) * LtV[11].x;
            if (max(e2.x, e2.y) < 0.99) {
                vec3 p = LT_Q(LtV[11]);
                f = mix(f, lt_cas(LtV[11], vec2(0.0, 0.5), LT_AT(p, LtV[11]), 0.8), k1);
            } else f = mix(f, 1.0, k1);
        }
        s = mix(s, f, k0);
    }
    return s * lt_flyers(P);
}
// one read, for leaves and blades: there are many, and they are small
float lt_sun1(vec3 P) {
    vec2 q = vec2(dot(P, LtV[6].xyz), dot(P, LtV[7].xyz));
    vec4 c = LtV[9];
    vec2 tile = vec2(0.0);
    vec2 e = abs(q - c.yz) * c.x;
    if (max(e.x, e.y) > 0.96) {
        c = LtV[10];
        tile = vec2(0.5, 0.0);
        e = abs(q - c.yz) * c.x;
        if (max(e.x, e.y) > 0.97) {
            c = LtV[11];
            tile = vec2(0.0, 0.5);
            e = abs(q - c.yz) * c.x;
            if (max(e.x, e.y) > 0.99) return 1.0;
        }
    }
    return lt_tap(vec3((q - c.yz) * c.x * 0.25 + 0.25 + tile, c.w - dot(P, LtDir) * LtV[8].w));
}
// how far HIGH draws the finest things, in metres; ULTRA goes on to the end
float lt_far = 80.0;
// how much of the sky a point sees, from heights seen from above
float lt_open(vec3 P, vec3 N) {
    vec4 t = LtV[12];
    vec3 p = P + N * 0.35;
    vec2 l = (p.xz - t.yz) * t.x;
    float k = smoothstep(0.85, 0.97, max(abs(l.x), abs(l.y)));
    if (LtV[13].y < 0.5 || k >= 1.0) return 1.0;
    vec2 uv = l * 0.25 + 0.75;
    float z = LtV[13].x - p.y * t.w;
    float m = t.x * 0.25;
    float zs = t.w;
#define LT_UP(x, y, h) lt_tap(vec3(uv + vec2(x, y) * m, z - (h) * zs))
    if (LtLevel < 1.5) {
        // three reads near by, one of them further out
        float one = LT_UP(0.9, 0.6, 0.8);
        if (distance(P, LtEye) < 25.0) one = 0.5 * (one + LT_UP(-0.9, -0.6, 0.8));
        return mix(one, 1.0, k);
    }
    if (LtLevel < 2.5) {
        // two rings: what stands beside it, and what is around
        float d = distance(P, LtEye);
        k = max(k, smoothstep(lt_far * 0.6, lt_far, d));
        if (k >= 1.0) return 1.0;
        float o = LT_UP(2.1, 2.4, 2.6) + LT_UP(-2.4, 2.1, 2.6) + LT_UP(-2.1, -2.4, 2.6) + LT_UP(2.4, -2.1, 2.6);
        // (from afar the closest ring is narrower than a dot of the heights)
        float n = d < 40.0 ? LT_UP(0.9, 0.3, 0.7) + LT_UP(-0.3, 0.9, 0.7) + LT_UP(-0.9, -0.3, 0.7) + LT_UP(0.3, -0.9, 0.7) : o;
        float w = d < 40.0 ? LT_UP(7.5, -1.5, 6.5) + LT_UP(-7.5, 1.5, 6.5) : o * 0.5;
        o = (n * 1.2 + o + w * 2.0) / 12.8;
        return mix(o, 1.0, k);
    }
    float o = LT_UP(0.0, 0.0, 0.4) * 0.8;
    o += LT_UP(0.9, 0.3, 0.7) + LT_UP(-0.3, 0.9, 0.7) + LT_UP(-0.9, -0.3, 0.7) + LT_UP(0.3, -0.9, 0.7);
    {
        o += LT_UP(2.1, 2.4, 2.6) + LT_UP(-2.4, 2.1, 2.6) + LT_UP(-2.1, -2.4, 2.6) + LT_UP(2.4, -2.1, 2.6);
        o += LT_UP(7.5, -1.5, 6.5) + LT_UP(1.5, 7.5, 6.5) + LT_UP(-7.5, 1.5, 6.5) + LT_UP(-1.5, -7.5, 6.5);
        o /= 12.8;
    }
    return mix(o, 1.0, k);
}

// what a surface mirrors: scenery taken from the middle of the map, the sky
// above and the ground below it
vec3 lt_mirror(vec3 r, float rough, float open) {
    vec3 gnd = LtGnd;
    vec3 c = r.y > 0.0 ? lt_sky(r) : gnd;
    c = mix(mix(LtHaze, gnd, 0.6), c, smoothstep(0.0, 0.06 + rough, abs(r.y)));
    if (LtHasEnv > 0.5 && LtCap < 0.5) {
        vec2 a = abs(r.xz);
        float m = max(a.x, a.y);
        float v = r.y / m;
        float f = a.x > a.y ? (r.x > 0.0 ? r.z / m * 0.5 + 0.5 : 2.5 - r.z / m * 0.5) : (r.z > 0.0 ? 1.5 - r.x / m * 0.5 : 3.5 + r.x / m * 0.5);
        if (abs(v) < 1.0) {
            vec4 e = textureLod(LtEnv, vec2(f * 0.25, v * 0.5 + 0.5), rough * 6.0);
            c = mix(c, e.rgb * e.rgb * 4.0 / max(e.a, 0.05), e.a * (1.0 - smoothstep(0.8, 1.0, v)) * smoothstep(-0.22, -0.04, v));
        }
    }
    return c * mix(0.25, 1.0, open);
}

// scanned materials: brightness as a share of the mean, slope along u and v.
// The steps of the ground come from outside, so changing the picture in the
// middle of a surface leaves no seam.
vec3 lt_tex(float which, vec2 p, vec2 dx, vec2 dy, float wide) {
    vec3 t = textureGrad(LtMat, vec3(p / wide, which), dx / wide, dy / wide).rgb;
    return vec3(t.r * 2.0, t.gb * 2.0 - 1.0);
}
// twice at other angles, changing over in patches: the tile never shows
vec3 lt_tex2(float which, vec2 p, vec2 dx, vec2 dy, float wide, float patch_) {
    vec3 a = lt_tex(which, p, dx, dy, wide);
    if (LtLevel < 1.5) return a;
    const mat2 T = mat2(0.788, 0.616, -0.616, 0.788);
    vec3 b = lt_tex(which, T * p + 0.37, T * dx, T * dy, wide * 1.31);
    b.yz = b.yz * T;
    return mix(a, b, smoothstep(0.35, 0.65, patch_ + (b.x - a.x) * 0.15));
}
#define LT_ASPHALT 0.0
#define LT_CONCRETE 1.0
#define LT_PLASTER 2.0
#define LT_BRICK 3.0
#define LT_LAWN 4.0
#define LT_WILD 5.0
#define LT_GRAVEL 6.0
#define LT_ROCK 7.0
#define LT_SAND 8.0
#define LT_PLANKS 9.0
#define LT_STEEL 10.0
#define LT_TILES 11.0
#define LT_LEAVES 12.0
#define LT_BARK 13.0
#define LT_AGE 14.0

// twigs of a scan in the cells of the painted atlas they stand for
vec4 lt_leaves(sampler2D old, vec2 uv) {
    // (blades have a sheet of their own)
    if (LtHasMat < 0.5 || textureSize(old, 0).x != 1024) return texture(old, uv);
    vec2 g = uv * 4.0;
    vec2 dx = dFdx(g) * 0.5;
    vec2 dy = dFdy(g) * 0.5;
    {
        vec2 c = floor(g);
        vec2 o = c.y < 0.5 ? (c.x < 1.5 ? c * 0.5 : vec2(-1.0)) : c == vec2(3.0, 2.0) ? vec2(0.0, 0.5) : c == vec2(0.0, 3.0) ? vec2(0.5) : vec2(-1.0);
        if (c == vec2(0.0, 1.0)) {
            const vec2 k = vec2(2.0, 3.4);
            return vec4(vec3(0.36, 0.30, 0.25) * (0.15 + 1.7 * textureGrad(LtMat, vec3(fract(g) * k, LT_BARK), dx * 2.0 * k, dy * 2.0 * k).r), 1.0);
        }
        if (o.x >= 0.0) {
            vec3 t = textureGrad(LtMat, vec3(o + fract(g) * 0.5, LT_LEAVES), dx, dy).rgb;
            return vec4(mix(vec3(0.88, 0.98, 0.66), vec3(0.95, 0.72, 0.58), t.b) * (0.12 + 1.30 * t.r), t.g);
        }
    }
    return textureGrad(old, uv, dx * 0.5, dy * 0.5);
}

// how smooth rain makes the ground: paving shines, grass and earth do not
float lt_soak = 0.16;
// where water stands on it, 0 to 1
float lt_pool = 1.0;
//WEAR
// how much sun a surface throws to the eye
float lt_lobe(vec3 N, vec3 V, float rough, float f0, float nl, float nv) {
    float a = max(rough * rough, 0.012);
    vec3 H = normalize(LtDir - V);
    float nh = max(dot(N, H), 0.0);
    float dd = nh * nh * (a * a - 1.0) + 1.0;
    float D = a * a / (dd * dd);
    float vh = 0.25 / (mix(nl, 1.0, a) * mix(nv, 1.0, a) + 0.05);
    float g = 1.0 - max(dot(H, -V), 0.0);
    float g2 = g * g;
    float fh = f0 + (1.0 - f0) * (g2 * g2 * g);
    return min(D * vh * fh, 60.0) * nl;
}
// N0 is the face, N the same with its relief; V runs from the eye
vec3 lt_shade(vec3 alb, vec3 N0, vec3 N, vec3 P, vec3 V, float rough, float f0, float ao) {
    float up = 0.5 + 0.5 * N.y;
    float open = (lt_seen < 0.0 ? lt_open(P, N0) : lt_seen) * ao;
    float nl = clamp(dot(N, LtDir), 0.0, 1.0);
    float face = smoothstep(0.0, 0.10, dot(N0, LtDir));
    float sun = 0.0;
    float d = LtLevel < 2.5 ? distance(P, LtEye) : 0.0;
    float soft = LtLevel < 1.5 ? 12.0 : 40.0;
    if (nl * face > 0.0) {
        // the default step: further off a soft edge is narrower than a dot
        if (d < soft) sun = lt_sun(P, N0) * face;
        else {
            sun = lt_sun1(P + (N0 + LtDir) * (0.10 + d * 0.005)) * face;
            if (d < 60.0 || LtLevel > 1.5) sun *= lt_flyers(P);
        }
    }
    if (LtWet > 0.0 && N0.y > 0.6) {
        // (grass drinks it, stone turns dark)
        alb *= 1.0 - (lt_soak > 0.5 ? 0.26 : 0.30 + 0.12 * lt_pool) * LtWet;
        rough = mix(rough, lt_soak, LtWet * (0.45 + 0.35 * lt_pool));
    }
    // light from the sky, more from its brighter side, and what the ground
    // and the walls around throw back
    vec3 amb = LtAmb * (up * open * (1.0 + 0.30 * dot(N, vec3(LtDir.x, 0.0, LtDir.z))));
    amb += LtGnd * ((1.0 - up) * (0.35 + 0.65 * open) + 0.30 * (1.0 - open) * (0.4 + 0.6 * open));
    // no roof is so tight that a pilot would see nothing below it
    amb += LtV[21].rgb * (1.0 - open);
    vec3 c = alb * (amb + LtSun * (nl * sun));
    // the shine: sun as a lobe, the rest as a mirror
    float nv = clamp(-dot(N, V), 0.02, 1.0);
    if (sun > 0.0 && (LtLevel > 1.5 || rough < (d < 50.0 ? 0.8 : 0.5))) {
        c += LtSun * (lt_lobe(N, V, rough, f0, nl, nv) * sun);
    }
    if (rough < 0.73) {
        float k = (1.0 - smoothstep(0.45, 0.75, rough));
        float g = 1.0 - nv;
        float g2 = g * g;
        float fr = f0 + (max(1.0 - rough, f0) - f0) * (g2 * g2 * g);
        c = mix(c, lt_mirror(reflect(V, N), rough, open), fr * k);
    }
    return c;
}

// air between here and the eye: the colour of the sky behind it
vec3 lt_air(vec3 c, vec3 V, float k) {
    // (lt_sky, level; near by there is next to none of it)
    if (k < 0.004) return c;
    float side = 0.5 + 0.5 * dot(V.xz, LtDir.xz) / max(length(V.xz) * length(LtDir.xz), 0.001);
    vec3 low = mix(LtHaze, mix(vec3(dot(LtHaze, vec3(0.21, 0.72, 0.07))), LtZen, 0.6), LtLow * (1.0 - side) * (1.0 - side * 0.5));
    float s = max(dot(V.xz, LtDir.xz), 0.0);
    s *= s; s *= s; s *= s;
    float t = s * s; t *= t; t *= t;
    return mix(c, low + LtSun * LtMie * (0.02 * s + 0.16 * t), k);
}

// the face itself where a mesh has no normals
vec3 lt_face(vec3 P, vec3 V) {
    vec3 n = normalize(cross(dFdx(P), dFdy(P)));
    return dot(n, V) > 0.0 ? -n : n;
}
