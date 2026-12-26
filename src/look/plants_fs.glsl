#version 100
precision highp float;
varying vec2 uv;
varying vec4 light;
varying vec4 fog;
#ifdef SNOWS
varying vec4 frost;
#endif
uniform sampler2D Texture;
void main() {
    vec4 t = texture2D(Texture, uv);
    if (t.a < fog.a) discard;
    vec3 col = t.rgb * t.rgb * light.rgb;
#ifdef SNOWS
    // needles are dull in winter; on the bright upper side of twigs lies snow, in lumps
    col *= vec3(0.70, 0.66, 0.92);
    vec2 lump = uv * 90.0;
    float some = 0.5 + 0.25 * sin(lump.x + 2.3 * sin(lump.y * 0.7)) + 0.25 * sin(lump.y * 1.3 + 1.7 * sin(lump.x * 0.9));
    float lies = smoothstep(0.86, 1.16, frost.a * 0.75 + some * 0.38 + dot(t.rgb, vec3(0.45)));
    col = mix(col, frost.rgb, lies);
#endif
    col = clamp(col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    gl_FragColor = vec4(mix(sqrt(col), fog.rgb, light.a), 1.0);
}
