#version 100
precision highp float;
varying vec2 uv;
varying vec4 light;
varying vec4 fog;
uniform sampler2D Texture;
void main() {
    vec4 t = texture2D(Texture, uv);
    if (t.a < fog.a) discard;
    vec3 col = t.rgb * t.rgb * light.rgb;
    col = clamp(col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    gl_FragColor = vec4(mix(sqrt(col), fog.rgb, light.a), 1.0);
}
