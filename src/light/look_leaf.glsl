    // light and haze come from the corners (plants_vs.glsl)
    vec3 col = t.rgb * t.rgb * light.rgb;
    gl_FragColor = vec4(lt_view(mix(col, fog.rgb, light.a)), 1.0);
}
