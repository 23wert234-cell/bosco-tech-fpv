    // light and haze come from the corners (plants_vs.glsl)
    vec3 col = t.rgb * t.rgb * light.rgb;
#ifdef NOON
    // (as in look.glsl)
    float day = (1.0 - LtLow) * (1.0 - LtLow) * (1.0 - LtNight);
    col = max(mix(vec3(dot(col, vec3(0.21, 0.72, 0.07))), col, 1.0 + 0.06 * day), 0.0);
    float mist = pow(light.a, 1.0 + 0.45 * day);
#else
    float mist = light.a;
#endif
    gl_FragColor = vec4(lt_view(mix(col, fog.rgb, mist)), 1.0);
}
