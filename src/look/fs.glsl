#version 100
precision highp float;
varying vec2 uv;
varying vec4 color;
varying vec3 wpos;
varying vec4 v_nrm;
// colour of the material, its normal (rg) and roughness (b)
uniform sampler2D Texture;
#if !defined(GROUND) && !defined(FARGROUND)
uniform sampler2D Nrm;
#endif
#ifndef LIT
// depth of what the sun sees: two dots beside each other in rg and ba
uniform sampler2D Shade;
#endif
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
// the same for the whole picture: light of the sun, the sky and the yard, the
// haze as light
uniform vec3 SunLight;
uniform vec3 SkyLight;
uniform vec3 YardLight;
uniform vec3 Haze;
// across, up and along the sunbeams; w: where its picture begins
uniform vec4 SunS;
uniform vec4 SunT;
uniform vec4 SunD;
// the wide one below it: its scale against the first, where it begins
uniform vec4 SunF;
// night, time, dots of the shadow picture
uniform vec4 Cfg;
// numbers of the material, see DRAWN
uniform vec4 P1;
uniform vec4 P2;
#define DUST P2.x
#ifndef RAIN
#define RAIN 0.0
#endif
#define BUMP P2.y
#define REFL P2.z
// P2.w: how much lt_wear adds
#ifdef GROUND
#define HUE P1.rgb
#else
#define SCALE P1.x
#define MEAN P1.y
#define STREAK P1.z
#define RUN P1.w
#endif
#ifdef FARGROUND
uniform sampler2D TexB;
#endif
#ifdef LAMPS
// lanterns, see lamps() in look.rs; where the picture begins, 1 / its side, how
// bright they are now
uniform sampler2D Lamps;
uniform vec4 LampsAt;
vec3 lamp_light(vec3 p, vec3 n) {
    vec2 at = (p.xz - LampsAt.xy) * LampsAt.z;
    if (LampsAt.w <= 0.0 || max(abs(at.x - 0.5), abs(at.y - 0.5)) > 0.499) return vec3(0.0);
    vec4 l = texture2D(Lamps, at);
    vec3 to = vec3((l.g - 0.502) * 18.0, l.a * 51.0 - 4.0 - p.y, (l.b - 0.502) * 18.0);
    // (on the tower they hang at every floor; what lies behind a wall sees nothing of them)
    float turned = dot(n, to) / (length(to) + 0.35);
    float high = max(abs(to.y) - 1.5, 0.0);
    return vec3(1.0, 0.42, 0.13) * (l.r * l.r * 2.0 * smoothstep(-0.25, 0.75, turned) / (1.0 + high * high * (l.a > 0.55 ? 0.006 : 0.22)) * LampsAt.w);
}
#ifdef LANTERN
// cloth and paper with a light in it: brightest where one looks through to it
vec3 lantern(float paper, float facing) {
    return mix(mix(vec3(0.70, 0.020, 0.004), vec3(1.0, 0.125, 0.014), facing * facing * facing), vec3(0.80, 0.40, 0.13) * 0.6, paper) * LampsAt.w;
}
#endif
#endif
#ifdef GROUND
// colour from the air with the open sky in a; the second material (as the
// first one: brightness, normal, roughness)
uniform sampler2D Map;
uniform sampler2D TexB;
// low corner and size of the square, which half of the map is its own (-1: all);
// mean brightness of both materials
uniform vec4 Area;
uniform vec4 Mean;
#endif

#if defined(GROUND) && defined(EVEN)
// two sizes of a picture, one turned, as strong as one of them: seen from
// above nothing comes back in rows
vec4 even(sampler2D s, vec4 a, vec2 q, float mean) {
    vec4 mid = vec4(sqrt(mean), 0.5, 0.5, a.a);
    return mid + (a + texture2D(s, mat2(0.80, 0.60, -0.60, 0.80) * q * 0.43 + 0.37) - 2.0 * mid) * vec4(0.72, 0.72, 0.72, 0.0);
}
#endif

// (with the light of light.rs, LIT, everything from `face` on is another, see
// light/look.glsl)
#if defined(RICH) && !defined(LIT)
// what stands around the yard, four sides of a box beside each other, sharp
// and below it soft (tools/look_env.py)
uniform sampler2D Env;
vec3 around(vec3 R, float soft) {
    vec2 a = abs(R.xz);
    vec2 s = step(0.0, R.xz);
    float side = a.x > a.y ? 2.0 - 2.0 * s.x : 3.0 - 2.0 * s.y;
    float u = a.x > a.y ? R.z * (2.0 * s.x - 1.0) / a.x : -R.x * (2.0 * s.y - 1.0) / a.y;
    float v = clamp((0.95 - R.y / max(a.x, a.y)) / 1.2, 0.01, 0.99);
    vec3 c = texture2D(Env, vec2((side + 0.5 + 0.497 * u) * 0.25, (v + soft) * 0.5)).rgb;
    c *= c;
    // (the film curve taken off)
    return c * (0.75 + 0.6 * c * c);
}
#endif

#ifndef LIT
#if defined(SOFT) && !defined(FLAT)
// how much of the sun's disc is seen: the higher above what throws the
// shadow, the softer its edge
float disc(vec2 g, float z, vec2 px, float hard) {
    float t = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671, 0.00584)))) * 6.283;
    vec2 r = vec2(cos(t), sin(t));
    vec2 q = vec2(-r.y, r.x);
    vec4 a = texture2D(Shade, (floor(g + r * 3.0) + 0.5) * px);
    vec4 b = texture2D(Shade, (floor(g - r * 3.0) + 0.5) * px);
    vec4 c = texture2D(Shade, (floor(g + q * 1.6) + 0.5) * px);
    vec4 d = texture2D(Shade, (floor(g - q * 1.6) + 0.5) * px);
    vec4 gap = vec4(a.x * 255.0 + a.y, b.x * 255.0 + b.y, c.x * 255.0 + c.y, d.x * 255.0 + d.y) - z;
    vec4 on = step(0.4, gap);
    float n = dot(on, vec4(1.0));
    if (n < 0.5) return hard;
    float wide = clamp(dot(gap, on) / n * 0.011 * length(SunS.xyz), 0.0, 3.5);
    if (wide < 0.6) return hard;
    float sum = 0.0;
    for (int i = 0; i < 6; i++) {
        float k = (float(i) + 0.5) / 6.0;
        float w = t + float(i) * 2.4;
        vec4 e = texture2D(Shade, (floor(g + vec2(cos(w), sin(w)) * sqrt(k) * wide) + 0.5) * px);
        sum += clamp((z - e.x * 255.0 - e.y) * 6.0 + 1.0, 0.0, 1.0) + clamp((z - e.z * 255.0 - e.w) * 6.0 + 1.0, 0.0, 1.0);
    }
    return mix(hard, sum / 12.0, smoothstep(0.6, 1.2, wide));
}
#endif

float sunlit(vec3 p, vec3 N) {
    // a wall the light runs along would shade itself (`disc` looks three dots around)
    float slant = 1.0 - dot(N, SunDir) * dot(N, SunDir);
    slant *= slant;
    slant *= slant * 4.2 * inversesqrt(dot(SunS.xyz, SunS.xyz));
    p += N * slant;
    vec2 g = vec2(dot(p, SunS.xyz) + SunS.w, dot(p, SunT.xyz) + SunT.w);
    float z = dot(p, SunD.xyz) + SunD.w;
    vec2 px = vec2(1.0, 0.5) / Cfg.z;
    float low = 0.0;
    // (nor does it reach further along the light than its numbers do)
    if (z < 1.0 || min(g.x, g.y) < 2.0 || max(g.x, g.y) > Cfg.z - 3.0) {
        p += N * slant * (0.5 / SunF.x - 1.0);
        g = vec2(dot(p, SunS.xyz) + SunS.w, dot(p, SunT.xyz) + SunT.w);
        z = dot(p, SunD.xyz) + SunD.w;
        g = (g - vec2(SunS.w, SunT.w)) * SunF.x + SunF.yz;
        if (min(g.x, g.y) < 2.0 || max(g.x, g.y) > Cfg.z - 3.0) return -1.0;
        z = (z - SunD.w) * 0.25 + SunF.w + 0.30;
        low = Cfg.z;
    }
    g -= 0.5;
    vec2 f = fract(g);
    g = floor(g) + vec2(0.5, 0.5 + low);
#if defined(LOW) || defined(FLAT)
    vec4 a = texture2D(Shade, (g + vec2(0.0, step(0.5, f.y))) * px);
    vec2 h = vec2(a.x * 255.0 + a.y, a.z * 255.0 + a.w);
#ifdef LOW
    // (its dots are twice as large)
    vec2 l = step(h, vec2(z + 0.45));
#else
    vec2 l = step(h, vec2(z + 0.08));
#endif
#ifndef LOW
    if (low > 0.0) {
        // its dots are large enough to be seen
        vec4 b = texture2D(Shade, (g + vec2(0.0, 1.0 - step(0.5, f.y))) * px);
        vec2 k = step(vec2(b.x * 255.0 + b.y, b.z * 255.0 + b.w), vec2(z + 0.2));
        float u = f.y > 0.5 ? 1.0 - f.y : f.y;
        return mix(mix(l.x, l.y, f.x), mix(k.x, k.y, f.x), u);
    }
#endif
    return mix(l.x, l.y, f.x);
#else
    vec4 a = texture2D(Shade, g * px);
    vec4 b = texture2D(Shade, (g + vec2(0.0, 1.0)) * px);
    vec4 h = vec4(a.x * 255.0 + a.y, a.z * 255.0 + a.w, b.x * 255.0 + b.y, b.z * 255.0 + b.w);
    vec4 l = clamp((vec4(z) - h) * 6.0 + 1.0, 0.0, 1.0);
    float hard = mix(mix(l.x, l.y, f.x), mix(l.z, l.w, f.x), f.y);
#ifdef SOFT
    if (low == 0.0) return disc(g, z, px, hard);
#endif
    return hard;
#endif
}
#endif

vec3 lin(vec3 c) { return c * c; }

#if defined(RUSTY) && !defined(LOW) || defined(FALLS)
float blot(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f *= f * (3.0 - 2.0 * f);
    vec4 h = fract(sin(mod(vec4(i.x, i.x + 1.0, i.x, i.x + 1.0), 97.0) * 12.99 + mod(vec4(i.y, i.y, i.y + 1.0, i.y + 1.0), 89.0) * 78.23) * 437.58);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}
#endif
void main() {
    vec3 view = wpos - CamPos;
    float d = length(view);
    vec3 V = -view / max(d, 0.001);
    vec3 N = normalize(v_nrm.xyz);
    vec3 L = SunDir;
    vec3 c;
    vec2 bend = vec2(0.0);
    float rough = 0.9;
    float sky = color.a;
    float metal = 0.0;
    float close = clamp(1.4 - d / 110.0, 0.0, 1.0);
    vec3 T = abs(N.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : normalize(vec3(N.z, 0.0, -N.x));

#ifdef PROPS
    c = lin(texture2D(Texture, uv).rgb) * color.rgb * 1.15;
    rough = texture2D(Nrm, uv).b;
#endif

#ifdef GLASS
    c = vec3(0.012, 0.016, 0.017) + 0.05 * color.rgb * texture2D(Nrm, uv * 0.31).b;
    rough = 0.08 + 0.25 * texture2D(Nrm, uv * 0.13).b;
#endif

#ifdef SOLID
#ifdef TURN
    // boards that lie: their grain runs level
#define AT uv.yx
#else
#define AT uv
#endif
#if defined(VARY) && !defined(LOW)
    // built by many hands: from spot to spot another piece of the picture, so
    // that a long wall seen from far shows no pattern
    float spot = texture2D(Nrm, uv * SCALE * 0.061 + 0.13).b * 1.3 + texture2D(Nrm, uv.yx * SCALE * 0.093 + 0.57).b * 1.3;
    spot *= 9.0;
    vec2 s1 = sin(vec2(3.0, 7.0) * floor(spot)) * 3.7;
    vec2 s2 = sin(vec2(3.0, 7.0) * (floor(spot) + 1.0)) * 3.7;
    vec3 t = texture2D(Texture, uv * SCALE + s1).rgb;
    vec3 t2 = texture2D(Texture, uv * SCALE + s2).rgb;
    float over = smoothstep(0.35, 0.65, fract(spot) - 0.25 * dot(t - t2, vec3(1.0)));
    t = mix(t, t2, over) * (0.90 + 0.20 * mix(fract(s1.x), fract(s2.x), over));
    // (the joints stay dark although two pictures meet)
    t *= mix(1.0, dot(t, vec3(0.333)) / MEAN, 0.6);
    vec4 n = mix(texture2D(Nrm, uv * SCALE + s1), texture2D(Nrm, uv * SCALE + s2), over);
#elif defined(CRAGGY)
    // rock of any shape: seen along the three axes
    vec3 axis = abs(N) * abs(N);
    axis *= axis;
    axis /= axis.x + axis.y + axis.z;
    vec2 sx = vec2(wpos.z + wpos.y * 0.18, wpos.z * 0.18 - wpos.y) * SCALE;
    vec2 sy = wpos.xz * SCALE;
    vec2 sz = vec2(wpos.x + wpos.y * 0.18, wpos.x * 0.18 - wpos.y) * SCALE;
    vec4 n = texture2D(Nrm, sx) * axis.x + texture2D(Nrm, sy) * axis.y + texture2D(Nrm, sz) * axis.z;
    vec3 t = texture2D(Texture, sx).rgb * axis.x + texture2D(Texture, sy).rgb * axis.y + texture2D(Texture, sz).rgb * axis.z;
    // (the scan is of red rock)
    t = mix(vec3(dot(t, vec3(0.35, 0.45, 0.20))), t, 0.22);
#else
    vec4 n = texture2D(Nrm, AT * SCALE);
    vec3 t = texture2D(Texture, AT * SCALE).rgb;
#endif
    // the same cloth in another size, so no spot comes back in rows
#ifdef LOW
    vec4 big = vec4(0.6);
#else
    vec4 big = texture2D(Nrm, uv * SCALE * 0.137 + 0.31);
#endif
    bend = (n.xy - 0.5) * 2.0;
#ifdef TURN
    bend = bend.yx;
#endif
    rough = n.b;
    float foot = v_nrm.w;
#ifdef METAL
    // paint, and rust where it wore off: at the edges and in old scratches
    float rust = smoothstep(0.0, 0.05, t.r - t.b + foot * 0.30 - 0.30 + (big.b - 0.7) * 0.25);
    vec3 paint = lin(color.rgb) * (0.70 + 0.40 * big.b) * (0.92 + 0.5 * (t.g - 0.25));
    c = mix(paint, lin(t) * vec3(1.35, 1.15, 1.05), rust);
    rough = mix(0.42 + 0.25 * big.b, 0.9, rust);
    bend *= 0.35 + 0.65 * rust;
#if defined(DOCK_STEEL) && !defined(LOW)
    // Narrow trails of oxide on vertical plates.
    float leak = texture2D(Nrm, uv * vec2(0.34, 0.021) + big.r * 0.014).b;
    float oxide = smoothstep(0.68, 0.83, leak + (big.b - 0.65) * 0.52 + (n.b - 0.6) * 0.21);
    // On the bow water collects on the welds and under the hawse.
    float bow = step(-82.0, wpos.x) * step(wpos.x, -68.0) * step(abs(wpos.z), 7.1);
    float anchor = (1.0 - smoothstep(0.06, 0.82, abs(wpos.x + 76.68 + 0.12 * (leak - 0.5))))
        * smoothstep(-3.5, 0.6, wpos.y) * step(wpos.y, 1.65);
    float weld = fract((2.6 - wpos.y) / 1.38);
    float run = smoothstep(0.53, 0.73, leak + 0.4 * (big.b - 0.65)) * (1.0 - weld);
    oxide = max(oxide * smoothstep(0.30, 0.7, foot), bow * max(anchor * (0.48 + leak), run * 0.68));
    oxide *= (1.0 - abs(N.y)) * close;
    c = mix(c, vec3(0.18, 0.056, 0.016) * (0.5 + t.r), oxide * 0.76);
#endif
#else
    c = lin(t / MEAN) * lin(color.rgb);
#ifdef LANTERN
    // (no blue at all: something with a light in it)
    float shines = step(color.b, 0.003);
    float paper = shines * step(0.2, color.g);
    c = mix(c, lin(t / MEAN) * vec3(0.46, 0.38, 0.26), paper);
#endif
    // rain runs down in stripes, dust of the yard splashes up
#ifndef LOW
    vec4 run = vec4(0.0);
    if (STREAK > 0.0) run = texture2D(Nrm, vec2(uv.x * 0.31, uv.y * 0.017 + 0.4), RAIN);
#endif
    float wall = 1.0 - smoothstep(0.35, 0.7, abs(N.y));
#ifdef LOW
    float dirt = 0.0;
#else
    float dirt = smoothstep(RUN, RUN + 0.16, run.b + (big.b - 0.6) * 0.5) * STREAK * wall;
#endif
    c *= mix(vec3(1.0), vec3(0.36, 0.30, 0.23), dirt);
#if defined(STUCCO) && !defined(LOW)
    // mended places have another tone; at the foot it falls off
    float old = texture2D(Nrm, uv * SCALE * 0.43 + vec2(0.71, 0.13)).b;
    c *= 1.0 - 0.17 * smoothstep(0.68, 0.72, old + (n.b - 0.6) * 0.1) + 0.10 * smoothstep(0.47, 0.43, old);
    float off = big.b * 0.6 + old * 0.5 + (n.b - 0.6) * 0.25 - max(foot, 0.0) * 0.17 - 0.64;
    float soft = 0.012 + d * 0.0008;
    float gone = smoothstep(-soft, soft, off) * wall * step(-5.0, foot);
    c = mix(c, vec3(0.200, 0.165, 0.125) * (0.45 + 0.9 * n.b) * t.r / MEAN, gone);
    // the broken edge throws a small shade
    c *= 1.0 - 0.45 * gone * (1.0 - smoothstep(soft, soft + 0.035, off));
#endif
#if defined(RUSTY) && !defined(LOW)
    // rust runs down from nails and joints, in spots it ate all of the zinc;
    // moss in cushions, most low on the slope
    float vein = blot(vec2(uv.x * 2.7, uv.y * 0.24)) * 0.6 + blot(vec2(uv.x * 7.1, uv.y * 0.6)) * 0.4;
    float spot = blot(uv * vec2(0.31, 0.37) + 5.3);
    float eaten = smoothstep(0.42, 0.60, vein * 0.52 + spot * 0.48 + (n.b - 0.44) * 0.9);
    c = mix(c, vec3(0.098, 0.038, 0.019) * (0.55 + 0.6 * t.r / MEAN) * (0.55 + 0.9 * vein), 0.86 * eaten);
    float cushion = smoothstep(0.50, 0.78, blot(uv * 0.8 + 11.0) * 0.6 + blot(uv * 3.7) * 0.4 + (n.b - 0.44) * 0.8) * smoothstep(0.5, 0.8, N.y);
    c = mix(c, vec3(0.048, 0.056, 0.018) * (0.5 + n.b), 0.78 * cushion);
    rough = mix(rough, 0.95, max(eaten, cushion));
#endif
#if defined(MOSS) && !defined(LOW)
    // soot and moss, most where the water stays
    float moss = texture2D(Nrm, uv * SCALE * 0.083 + 0.17).b;
    moss = smoothstep(0.02, 0.16, (moss - big.b * 0.4) - 0.40 + (n.b - 0.6) * 0.3);
    c = mix(c, vec3(0.085, 0.080, 0.045) * (0.5 + t.r / MEAN * 0.5), 0.42 * moss);
#endif
#if defined(LIT) && defined(WEAR)
    // rain dries in large spots, most on roofs
    c *= 1.0 + (big.b - 0.6) * mix(0.30, 1.0, smoothstep(0.5, 0.9, N.y));
#endif
    float dust = exp(-max(foot, 0.0) * 1.1) * (0.45 + 0.75 * big.b) * wall;
#if defined(LIT) && defined(WEAR)
    // near by lt_wear sees to it
    dust *= mix(1.0, smoothstep(0.5, 1.0, d / (LtLevel < 1.5 ? 45.0 : 130.0)), min(P2.w, 1.0));
#endif
    // what lies flat collects it
    dust = max(dust, smoothstep(0.7, 0.95, N.y) * (0.25 + 0.5 * big.b));
    c = mix(c, vec3(0.255, 0.215, 0.165) * (0.7 + 0.5 * n.b), clamp(dust * DUST, 0.0, 0.85));
    rough = mix(rough, 0.95, clamp(dust, 0.0, 1.0));
#ifdef DOCK_WALL
    // The high-water stain, and patchy wet slabs down by the drains.
    float soaked = 1.0 - smoothstep(-0.28, 0.14, wpos.y + (n.b - 0.5) * 0.38);
    float damp = soaked * smoothstep(0.4, 0.72, big.b + (n.b - 0.6) * 0.5);
    c *= mix(vec3(1.0, 0.97, 0.91), vec3(0.46, 0.43, 0.38), 0.45 * soaked + 0.55 * damp);
    rough = mix(rough, 0.60, damp);
    // (mud of the lake in the pores: grey-brown in the shade as well)
    float bottom = (1.0 - step(-5.45, wpos.y)) * smoothstep(0.9, 0.99, N.y);
    c *= mix(vec3(1.0), vec3(1.10, 0.96, 0.80), bottom);
#ifndef LOW
    float silt = smoothstep(0.52, 0.81, big.b + 0.29 * (n.r - 0.5));
    c = mix(c, vec3(0.18, 0.087, 0.034) * (0.4 + n.b), wall * dirt * 0.5);
    // Wet where it runs to the drains, in broken patches with a tide mark of silt.
    float lies = texture2D(Nrm, wpos.xz * vec2(0.013, 0.027), 3.0).b * 0.72 + texture2D(Nrm, wpos.zx * 0.19 + 0.3).b * 0.18 + n.b * 0.10
        + 0.05 * smoothstep(5.0, 10.0, abs(wpos.z)) * 0.25 - 0.805;
    float wets = smoothstep(-0.004, 0.010, lies) * bottom;
    c *= 1.0 - 0.52 * wets;
    c = mix(c, vec3(0.150, 0.112, 0.070) * (0.5 + n.b), 0.5 * bottom * smoothstep(-0.022, -0.004, lies) * (1.0 - wets));
    rough = mix(rough, 0.48, wets);
    // Pockets of still water in the recessed drains, silt on the flats.
    float standing = bottom * (1.0 - step(-5.6, wpos.y)) * smoothstep(0.34, 0.72, silt);
    c = mix(c, vec3(0.082, 0.070, 0.052) * (0.5 + n.b), silt * bottom * 0.6);
    rough = mix(rough, 0.55, standing);
    bend *= 1.0 - 0.5 * max(standing, wets);
#endif
#endif
#endif
#endif

#ifdef FALLS
    // water on its way down (r: how steep, g: across): threads and veils that
    // run, dark and clear where it is level
    float fast = Cfg.y * (1.6 + 5.5 * color.r);
    float veil = blot(vec2(uv.x * 0.9, (uv.y - fast) * 0.16)) * 0.5 + blot(vec2(uv.x * 2.6 + 7.0, (uv.y - fast * 1.2) * 0.42)) * 0.5;
    float thread = blot(vec2(uv.x * 9.0, (uv.y - fast * 1.35) * 0.9));
    float side = 1.0 - abs(color.g * 2.0 - 1.0);
    if (color.b > 0.75) {
        // a high fall: whole and white, strands in it, frayed only at its rims;
        // from afar all of it is softer
        float afar = smoothstep(70.0, 320.0, d);
        float fray = (blot(vec2(uv.x * 1.3, (uv.y - fast) * 0.07)) - 0.5) * 0.55 + (blot(vec2(uv.x * 5.0, (uv.y - fast) * 0.22)) - 0.5) * 0.35 * (1.0 - afar);
        float grain = fract(52.98 * fract(dot(gl_FragCoord.xy, vec2(0.0671, 0.00584))));
        float body = side + fray * (1.0 - side);
        if (body < 0.16 + 0.26 * grain) discard;
        float strand = blot(vec2(uv.x * 7.0, (uv.y - fast * 1.25) * 0.30)) * 0.6 * (1.0 - 0.7 * afar) + 0.21 * afar + veil * 0.4;
        // (longer ones are seen from afar)
        strand += (blot(vec2(uv.x * 0.8 + 3.0, (uv.y - fast) * 0.035)) - 0.5) * 0.7;
        c = mix(vec3(0.12, 0.14, 0.15), vec3(0.42, 0.46, 0.48), smoothstep(0.20, 0.95, strand * 0.75 + body * 0.45));
        rough = 0.7;
        bend *= 0.2;
    } else {
    if (side + (veil - 0.5) * 0.7 + (blot(vec2(uv.x * 3.0, uv.y * 0.7)) - 0.5) * 0.5 + (blot(vec2(uv.x * 11.0, uv.y * 2.1)) - 0.5) * 0.45 < 0.24) discard;
    float white = smoothstep(0.30, 0.62, veil * 0.55 + thread * 0.35 + color.r * 0.42 - 0.12) * smoothstep(0.10, 0.55, color.r + 0.18 * veil);
    c = mix(vec3(0.018, 0.026, 0.026), vec3(0.36, 0.40, 0.42) * (0.55 + 0.75 * thread), white);
    rough = mix(0.12, 0.6, white);
    bend *= 0.4;
    }
#endif

#if defined(SNOWS) && defined(PURE) && defined(SOLID)
    // wind and thaw leave no snow of one tone
    c *= 1.0 + (big.b - 0.74) * 1.4 + (n.b - 0.74) * 1.0;
#endif
#if defined(SNOWS) && !defined(PURE) && (defined(SOLID) || defined(PROPS))
    // snow on all that looks up and has the sky over it, blown against the foot
#ifdef SOLID
    float loose = big.b - 0.6 + (n.b - 0.6) * 0.5;
    float drift = smoothstep(0.34, 0.10, foot + loose * 0.8) * step(-1.5, foot) * 0.85;
#ifdef METAL
    drift = 0.0;
#endif
#else
    float loose = rough - 0.6;
    float drift = 0.0;
#endif
    float snow = max(smoothstep(0.56, 0.74, N.y + loose * 0.35), drift) * smoothstep(0.22, 0.45, color.a);
#ifdef THAWED
    // where it slid off a rest sticks to the shingles
    snow *= smoothstep(0.50, 0.62, loose) * 0.75;
#endif
    c = mix(c, vec3(0.62, 0.655, 0.71) * (0.94 + 0.12 * loose), snow);
    rough = mix(rough, 0.85, snow);
    bend *= 1.0 - 0.7 * snow;
    metal = snow;
#endif

#ifdef GROUND
    vec2 q = wpos.xz;
    vec2 at = clamp((q - Area.xy) / Area.z, 0.0005, 0.9995);
    // (below nought: there is only one square)
    vec4 g = texture2D(Map, vec2(Area.w < 0.0 ? at.x : (at.x + Area.w) * 0.5, at.y));
#ifdef SNOWS
    vec3 air = lin(g.rgb) * 0.73;
#else
    vec3 air = lin(g.rgb) * 0.56;
#endif
    sky = g.a;
    // large spots, worked out for every corner
    float far = color.r;
    float w = color.a;
    T = vec3(1.0, 0.0, 0.0);
#ifdef CLIFF
    // seen from the side the wall faces
    vec2 pa = vec2(mix(q.x, q.y, step(abs(N.z), abs(N.x))), -wpos.y);
    // beds of stone: larger and tilted
    // (from above where it is hardly steep)
    pa = mix(pa, q, step(0.74, N.y));
    pa = vec2(pa.x + pa.y * 0.18, pa.y - pa.x * 0.18) * 0.19;
#ifndef LOW
    // darker beds and stained streaks, seen from far
    vec4 m = texture2D(TexB, pa * 0.23 + 0.4);
    float beds = texture2D(TexB, vec2(pa.x * 0.071 + pa.y * 0.02, pa.y * 0.26 + m.r * 0.16)).r;
    float run = texture2D(TexB, vec2(pa.x * 0.19 + m.r * 0.2, pa.y * 0.031)).r;
#else
    vec4 m = texture2D(TexB, pa * 0.23 + 0.4);
#endif
    vec2 nb = (m.gb - 0.5) * 1.6;
#ifndef FLAT
    vec4 m2 = texture2D(TexB, pa);
    nb += (m2.gb - 0.5) * 2.0 * close;
    m.r = m2.r * (0.45 + 0.55 * m.r / 0.4);
#endif
    if (N.y < 0.8) T = normalize(vec3(N.z, 0.0, -N.x) + 0.0001);
    w = smoothstep(0.16, 0.40, 1.0 - N.y + (m.r - 0.4) * 0.5) * w;
#else
    vec4 m = texture2D(TexB, q * Mean.w);
#ifdef EVEN
    m = even(TexB, m, q * Mean.w, Mean.y);
#endif
    vec2 nb = (m.gb - 0.5) * 2.0;
#endif
    float det = m.r * m.r / Mean.y;
#ifdef FLAT
    // far off only one of the two is looked at
    w = smoothstep(0.30, 0.70, w + (far - 0.5) * 0.5);
#ifdef CLIFF
    bend = nb * w;
#endif
#else
    bend = nb;
    rough = m.a;
#ifndef ONE
    vec4 k = texture2D(Texture, q * Mean.z);
#ifdef EVEN
    k = even(Texture, k, q * Mean.z, Mean.x);
#endif
    float da = k.r * k.r / Mean.x;
#ifndef CLIFF
    w = smoothstep(0.30, 0.70, w + (det - da) * 0.10 + (far - 0.5) * 0.5);
#endif
    det = mix(da, det, w);
    bend = mix((k.gb - 0.5) * 2.0, nb, w);
    rough = mix(k.a, m.a, w);
#endif
#endif
    float fade = 0.35 + 0.65 * close;
#ifdef CLIFF
#ifdef SNOWS
    // bare rock between ledges full of snow
    air = mix(air, vec3(0.235, 0.232, 0.235), w);
#endif
#ifndef LOW
    air *= mix(1.0, clamp(beds * beds / 0.150, 0.35, 1.9) * clamp(run / 0.387, 0.7, 1.3), 0.85 * w);
#endif
#elif defined(RICH)
    // larger spots of the same ground, turned: nothing comes back in rows
    float spots = texture2D(TexB, mat2(0.80, 0.60, -0.60, 0.80) * q * 0.061 + 0.37).r;
    air *= mix(1.0, spots * spots / Mean.y, 0.42);
#endif
#if !defined(CLIFF) && !defined(SNOWS)
    // blades of grass shade each other
    air *= mix(vec3(1.0), vec3(0.70, 0.66, 0.62), w * P1.w);
#endif
    // the scan's brightness and some of its colour; what lies deep is browner
#ifdef SNOWS
    vec3 hue = mix(vec3(0.90, 0.97, 1.08), vec3(0.985, 1.0, 1.02), clamp(det, 0.0, 1.0));
#define TINT hue
#else
    vec3 hue = mix(vec3(1.142, 0.976, 0.803), vec3(1.071, 0.993, 0.884), clamp(det, 0.0, 1.0));
#define TINT HUE
#endif
#ifdef ONLYDIRT
    c = air * mix(vec3(1.0), det * hue, fade) * (0.70 + 0.55 * far);
#else
    c = air * mix(vec3(1.0), det * mix(hue, TINT, w), fade) * (0.70 + 0.55 * far);
#endif
#ifdef SLABS
    // Tar in the seams of the six-metre concrete apron.
    vec2 edge = abs(fract((q + vec2(50.0, 0.0)) / 6.0 + 0.5) - 0.5) * 6.0;
    float seam = 1.0 - smoothstep(0.01, 0.038 + d * 0.001, min(edge.x, edge.y) + (m.r - 0.6) * 0.10);
    c *= 1.0 - seam * w * 0.7 * close;
    // Faded safety lines beside the crane rails and along the launch lane.
    float rail = abs(abs(q.y) - 20.2) + max(abs(q.x + 42.5) - 51.0, 0.0);
    vec2 pad = abs(q - vec2(-16.0, 66.0));
    float lane = abs(pad.y - 3.5) + max(abs(q.x + 49.0) - 42.0, 0.0);
    float mark = abs(max(pad.x, pad.y) - 1.75) + max(1.0 - min(pad.x, pad.y), 0.0);
    float stripe = 1.0 - smoothstep(0.049, 0.08 + 0.001 * d, min(mark, min(rail, lane)));
    c = mix(c, vec3(0.58, 0.35, 0.045) * det, stripe * w * close * smoothstep(0.47, 0.70, m.r + (far - 0.45) * 0.32) * (1.0 - seam));
#ifndef LOW
    // Parallel tyre scuffs turning towards the quay; scattered oil drops.
    float tread = abs(abs(length(q - vec2(-28.0, 43.0)) - 21.8) - 0.82);
    float rub = (1.0 - smoothstep(0.065, 0.16, tread)) * smoothstep(39.0, 57.0, q.y);
    vec2 drip = fract(q * vec2(1.7, 2.2) + m.r * 0.21) - 0.5;
    float drops = (1.0 - smoothstep(0.03, 0.14, length(drip))) * smoothstep(0.73, 0.86, far) * step(pad.y, 3.0);
    c *= 1.0 - w * close * (0.35 * rub * smoothstep(0.36, 0.70, m.r) + 0.56 * drops);
#endif
#endif
#ifndef CLIFF
    bend *= fade;
#endif
#ifndef DRY
    // puddles and wet ground where the yard dips
    float wet = color.b;
#ifdef SNOWS
    // ice the wind swept bare: dark, with white cracks and blown snow on it
    float pool = smoothstep(0.30, 0.62, wet + (0.80 - m.r) * 0.25 + (far - 0.5) * 0.45) * step(0.01, wet);
    // (soft: the picture seen from afar)
    vec2 bow = texture2D(TexB, q * 0.021, 3.0).rg + texture2D(TexB, q.yx * 0.0083, 2.0).gr;
    vec2 way = fract(vec2(q.x * 0.071 + q.y * 0.022 + bow.x * 2.6, q.y * 0.052 - q.x * 0.031 + bow.y * 2.8)) - 0.5;
    vec2 thin = smoothstep(vec2(0.0045 + d * 0.00012), vec2(0.0), abs(way));
    // hoar on the ice, white bubbles in it
    float crack = clamp(max(thin.x, thin.y) * 0.75 * clamp(1.3 - d / 90.0, 0.0, 1.0) + smoothstep(0.42, 0.9, bow.x) * 0.22 + (far - 0.4) * 0.5, 0.0, 1.0);
    rough = mix(rough, 0.12, pool);
    bend *= 1.0 - pool * 0.9;
    c = mix(c, mix(vec3(0.045, 0.090, 0.115), vec3(0.42, 0.50, 0.55), crack), pool * 0.93);
#else
    c *= 1.0 - 0.5 * smoothstep(0.12, 0.50, wet + (0.45 - m.r) * 0.5 + (far - 0.5) * 0.4) * step(0.01, wet);
    float pool = smoothstep(0.42, 0.92, wet + (0.45 - m.r) * 0.6 + (far - 0.5) * 0.5);
#ifdef SLABS
    pool *= 0.68 * smoothstep(0.997, 0.999, N.y);
#endif
    rough = mix(rough, 0.05, pool);
    bend *= 1.0 - pool;
    c = mix(c, vec3(0.055, 0.048, 0.038), pool * 0.7);
#endif
#endif
#endif

#ifdef FARGROUND
    vec4 g = texture2D(Texture, wpos.xz / 2560.0 + 0.5);
#ifdef SNOWS
    // dark is wood, frosted; all else lies under snow
    float wood = smoothstep(0.40, 0.26, dot(g.rgb, vec3(0.3, 0.5, 0.2)));
    c = mix(lin(color.rgb) * 0.73, mix(vec3(0.60, 0.635, 0.69), vec3(0.085, 0.098, 0.095), wood * 0.85), v_nrm.w);
#else
    c = lin(mix(color.rgb, g.rgb, v_nrm.w)) * 0.50;
#endif
#ifndef SNOWS
    // meadows shade themselves
    c *= mix(vec3(1.0), vec3(0.80, 0.74, 0.70), clamp((g.g - (g.r + g.b) * 0.5) * 9.0, 0.0, 1.0) * v_nrm.w);
#endif
    // beds of stone where it is steep, loose stones where it isn't
    vec3 A = abs(N);
    float steep = smoothstep(0.95, 0.82, N.y);
    vec2 pa = vec2(mix(wpos.x, wpos.z, step(A.z, A.x)), -wpos.y);
    pa = vec2(pa.x + pa.y * 0.18, pa.y - pa.x * 0.18);
    vec4 n = texture2D(TexB, mix(wpos.xz * 0.23, pa * 0.043, steep));
    float st = n.r * n.r / 0.150;
#ifdef SNOWS
    c *= mix(1.0, st, 0.10 + 0.8 * steep);
#elif defined(LOW)
    c *= mix(1.0, st, 0.9);
#else
    c *= mix(1.0, st * (0.6 + texture2D(TexB, mix(wpos.zx * 0.0063, pa * 0.0083, steep)).r), 0.9);
#ifdef SCRUB
    // bushes one by one, closer together here and there
    float b1 = texture2D(TexB, wpos.xz * 0.0043 + 0.2).r;
    float b2 = texture2D(TexB, wpos.zx * 0.0011 + 0.6).r;
    float bush = smoothstep(0.41, 0.46, b1 * 0.65 + b2 * 0.35) * (1.0 - steep);
    c = mix(c, vec3(0.040, 0.048, 0.020), 0.60 * bush);
    c = mix(c, vec3(0.150, 0.122, 0.062), 0.50 * smoothstep(0.41, 0.35, b2) * (1.0 - bush) * (1.0 - steep));
#endif
#endif
    // the picture is smeared where it was seen from the side
#ifdef SNOWS
    c = mix(c, vec3(0.20, 0.20, 0.205) * st, 0.85 * smoothstep(0.76, 0.56, N.y + (n.r - 0.4) * 0.35));
#else
    c = mix(c, vec3(0.115, 0.11, 0.095) * st, 0.55 * smoothstep(0.80, 0.60, N.y));
#endif
    bend = (n.gb - 0.5) * 1.4 * clamp(1.3 - d / 900.0, 0.0, 1.0);
    T = vec3(1.0, 0.0, 0.0);
#endif

#if defined(LOW) && defined(GROUND) && !defined(CLIFF)
    // as smooth as the squares without water beside it
    bend = vec2(0.0);
#endif
    vec3 B = cross(N, T);
    vec3 M = normalize(N + (T * bend.x + B * bend.y) * close * BUMP);
    float face = smoothstep(-0.02, 0.10, dot(N, L));
#ifdef FARGROUND
    float open = 1.0;
#else
    // (what faces away has no need to ask)
    float open = face > 0.0 ? sunlit(wpos + N * (0.05 + d * 0.0006), N) : 1.0;
    if (open < 0.0) open = 1.0;
#endif
    float day = 1.0 - Cfg.x * 0.93;
    float ndl = dot(M, L);
    float lit = max(ndl, 0.0);
    vec3 sunc = SunLight;
    vec3 blue = SkyLight;
    // light from above, and thrown back by the pale yard
    vec3 amb = mix(YardLight, blue * 1.12, M.y * 0.5 + 0.5);
    amb *= 0.05 + 0.95 * sky * (0.45 + 0.55 * sky);
#ifdef DOCK_WALL
    // down in the dock hull and walls throw back the light, little of the sky does
    amb = mix(amb, dot(amb, vec3(0.3, 0.5, 0.2)) * vec3(1.12, 0.99, 0.82), 0.85 * soaked);
#endif
    // the light that finds its way in through gates and leaves
    amb += vec3(0.052, 0.050, 0.045) * (1.0 - sky) * (0.05 + 0.95 * day);
    vec3 col = c * (sunc * lit * open * face + amb);
#if !defined(FLAT) && !defined(DRY) && (!defined(LOW) || defined(GLASS) || defined(METAL))
    vec3 H = normalize(L + V);
    float a2 = rough * rough;
    a2 = max(a2 * a2, 0.0012);
    float nh = max(dot(M, H), 0.0);
    float den = nh * nh * (a2 - 1.0) + 1.0;
    float fr = 0.04 + 0.96 * pow(1.0 - max(dot(M, V), 0.0), 5.0) * (1.0 - rough * 0.85);
    col += sunc * lit * open * face * min(a2 / (den * den) * 0.045, 6.0);
    vec3 R = reflect(-V, M);
    vec3 env = mix(vec3(0.20, 0.18, 0.15), mix(Haze, blue * 1.3, clamp(R.y * 1.6, 0.0, 1.0)), smoothstep(-0.12, 0.10, R.y)) * day;
#ifdef DOCK_WALL
    env = mix(env, vec3(0.19, 0.165, 0.13) * day, 0.88 * soaked);
#endif
#ifdef RICH
#if defined(GLASS) || defined(METAL) || defined(GROUND)
    // no pane is quite even
#ifdef GLASS
    R += (texture2D(Nrm, uv * 0.09).rgb - 0.5) * 0.05;
#endif
    vec3 seen = vec3(0.0);
#ifdef METAL
    if (fr * (1.0 - rough) * (1.0 - rough) * sky * REFL > 0.002)
#endif
#ifdef GROUND
    if (pool > 0.0)
#endif
    seen = around(R, step(0.2, rough));
    seen = mix(seen, Haze, smoothstep(900.0, 250.0, FogRange.y) * 0.8) * mix(vec3(1.0), Haze * 1.6, 0.4) * (0.04 + 0.96 * day);
#endif
#endif
#if defined(RICH) && defined(GLASS)
    col += seen * (0.16 + 0.84 * pow(1.0 - max(dot(N, V), 0.0), 5.0)) * (0.25 + 0.75 * sky);
#elif defined(RICH) && defined(METAL)
    col += seen * fr * (1.0 - rough) * (1.0 - rough) * sky * REFL * 2.0;
#else
    col += env * fr * (1.0 - rough) * (1.0 - rough) * sky * REFL;
#endif
#if defined(RICH) && defined(GROUND)
    env = seen;
#endif
#ifdef GROUND
    col += env * vec3(0.92, 0.93, 0.95) * fr * pool * 0.9;
#endif
#endif
#ifdef WET
    // the sky in the puddles, nothing else
    col += mix(Haze, blue * 1.3, 0.35) * day * (0.05 + 0.85 * pow(1.0 - max(V.y, 0.0), 5.0)) * pool * 0.9;
#endif
#ifdef GLASS
    // somebody works late
    col += vec3(1.0, 0.62, 0.26) * Cfg.x * step(0.5, color.b) * 0.8;
#endif
#ifdef LAMPS
    col += c * lamp_light(wpos, M) * 1.6;
#ifdef LANTERN
    col = mix(col, max(col * 0.3, lantern(paper, max(dot(N, V), 0.0)) * 1.5), shines * min(LampsAt.w * 2.0, 1.0));
#endif
#endif
    // film curve, then to the screen's scale
    col *= 0.92;
    col = clamp(col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    col = sqrt(col);
    float mist = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    mist = 1.0 - (1.0 - mist) * (1.0 - mist);
    float toward = max(dot(-V, L), 0.0);
    toward *= toward;
    vec3 fog = mix(FogColor, mix(FogColor, SunColor, 0.42), toward * toward * 0.5 * day);
    gl_FragColor = vec4(mix(col, fog, mist * 0.95), 1.0);
}
