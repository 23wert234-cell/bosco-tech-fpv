    // light and haze come from the corners (plants_vs.glsl)
    vec3 col = t.rgb * t.rgb * light.rgb;
#ifdef SNOWS
    // needles are dull in winter; on the bright upper side of twigs lies snow, in lumps
    col *= vec3(0.70, 0.66, 0.92);
    vec2 lump = uv * 90.0;
    float some = 0.5 + 0.25 * sin(lump.x + 2.3 * sin(lump.y * 0.7)) + 0.25 * sin(lump.y * 1.3 + 1.7 * sin(lump.x * 0.9));
    float lies = smoothstep(0.86, 1.16, frost.a * 0.75 + some * 0.38 + dot(t.rgb, vec3(0.45)));
    col = mix(col, frost.rgb, lies);
#endif
#ifdef MISTY
    // the green of wet birches under clouds
    col = mix(vec3(dot(col, vec3(0.21, 0.72, 0.07))), col, 0.86) * vec3(0.88, 0.84, 0.86);
#endif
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
