#version 100
// plants are lit corner by corner: they cover each other many times over
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec2 uv;
varying highp vec4 light;
varying highp vec4 fog;
#ifdef SNOWS
varying highp vec4 frost;
#endif
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 CamPos;
uniform vec3 FogColor;
uniform vec2 FogRange;
uniform vec3 SunDir;
uniform vec3 SunColor;
uniform vec4 Cfg;
// one tree alone: its sun in x
uniform vec4 Wood;
#ifdef LIT
// the light of light.rs, see chunk.glsl
uniform vec4 LtV[22];
vec3 air(vec3 V) {
    vec3 sun = LtV[8].xyz;
    vec3 haze = LtV[3].rgb;
    float side = 0.5 + 0.5 * dot(V.xz, sun.xz) / max(length(V.xz) * length(sun.xz), 0.001);
    vec3 low = mix(haze, mix(vec3(dot(haze, vec3(0.21, 0.72, 0.07))), LtV[2].rgb, 0.6), LtV[4].w * (1.0 - side) * (1.0 - side * 0.5));
    float s = max(dot(V.xz, sun.xz), 0.0);
    s *= s; s *= s; s *= s;
    float t = s * s; t *= t; t *= t;
    return low + LtV[1].rgb * LtV[3].w * (0.02 * s + 0.16 * t);
}
#endif
vec3 lin(vec3 c) { return c * c; }
void main() {
    vec4 w = Model * vec4(position, 1.0);
    gl_Position = Projection * w;
    uv = texcoord;
    vec4 n = unpack(normal);
    vec3 view = w.xyz - CamPos;
    float d = length(view);
    vec3 V = -view / max(d, 0.001);
    vec3 N = normalize(mat3(Model[0].xyz, Model[1].xyz, Model[2].xyz) * n.xyz);
    // leaves have no back
    if (dot(N, V) < 0.0) N = normalize(N + V * 0.6);
    vec4 c = color0 / 255.0;
    float day = 1.0 - Cfg.x * 0.93;
    float open = mix(n.w, Wood.x, Wood.y);
    float lit = max(dot(N, SunDir) * 0.7 + 0.3, 0.0) * 0.95;
    vec3 sunc = lin(SunColor) * vec3(1.0, 0.955, 0.87) * 2.15 * day;
    vec3 blue = vec3(0.30, 0.42, 0.62) * mix(vec3(1.0), lin(FogColor) * 1.6, 0.4) * (0.13 + 0.87 * day);
    vec3 amb = mix(vec3(0.20, 0.175, 0.145) * (0.1 + 0.9 * day), blue * 1.12, N.y * 0.5 + 0.5);
    amb *= 0.05 + 0.95 * c.a * (0.45 + 0.55 * c.a);
    float toward = max(dot(-V, SunDir), 0.0);
    // sun through the leaves
    vec3 l = sunc * open * (lit + vec3(0.85, 1.1, 0.4) * 0.19 * toward * toward * toward) + amb;
    float mist = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    mist = 0.95 * (1.0 - (1.0 - mist) * (1.0 - mist));
    light = vec4(c.rgb * l * 3.13, mist);
#ifdef SNOWS
    frost = vec4(l * vec3(0.62, 0.655, 0.71), (0.35 + 0.65 * smoothstep(0.05, 0.75, n.y)) * smoothstep(0.15, 0.6, c.a));
#endif
#ifdef LIT
    amb = LtV[5].rgb * ((0.5 + 0.5 * N.y) * c.a) + LtV[4].rgb * (0.5 - 0.5 * N.y) + LtV[21].rgb * (1.0 - c.a);
    l = LtV[1].rgb * open * (lit + vec3(0.85, 1.1, 0.4) * 0.20 * toward * toward * toward) + amb;
    light = vec4(c.rgb * l * 2.85, max(mist, 0.03 * min(d / 420.0, 1.0)));
#ifdef SNOWS
    // snow lies where the sky is open and the leaf looks up
    frost = vec4(l * vec3(0.62, 0.655, 0.71), (0.35 + 0.65 * smoothstep(0.05, 0.75, n.y)) * smoothstep(0.15, 0.6, c.a));
#endif
    fog = vec4(air(-V), mix(0.42, 0.24, clamp(d / 120.0, 0.0, 1.0)));
#ifdef MISTY
    float bank = ms_bank(w.xyz, d, LtV[0].z);
    fog.rgb = mix(fog.rgb, LtV[1].rgb * 0.12 + LtV[5].rgb * 0.58, bank / max(bank + light.a, 0.001));
    light.a = 1.0 - (1.0 - light.a) * (1.0 - bank);
#endif
    return;
#endif
    toward *= toward;
    // colour of the haze, and from where on a leaf is one
    fog = vec4(mix(FogColor, mix(FogColor, SunColor, 0.42), toward * toward * 0.5 * day), mix(0.42, 0.24, clamp(d / 120.0, 0.0, 1.0)));
}
