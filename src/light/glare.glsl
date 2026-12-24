void main() {
    // no halo while something stands before the sun; it fades at the edge
    vec3 side = normalize(cross(LtDir, vec3(0.0, 1.0, 0.0) + LtDir.zxy * 0.01));
    float s = 0.0;
    for (int i = 0; i < 5; i++) s += lt_sun(LtEye + LtDir * 0.4 + side * (float(i) - 2.0) * 0.12, LtDir);
    gl_FragColor = vec4(color.rgb, color.a * texture2D(Texture, uv).a * smoothstep(0.0, 4.5, s) * 0.8);
}
