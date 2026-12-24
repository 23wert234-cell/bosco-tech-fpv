    // the old light ends here; see light.rs
    float sky = pow(color.g, 1.5);
    vec3 alb = lt_lin(albedo);
    // light and shade only: the blocks keep their flat faces
    float nl = max(dot(N, LtDir), 0.0);
    float sun = nl > 0.0 ? lt_sun(wpos, N) : 0.0;
    // two sides of a block never look the same
    vec3 amb = LtAmb * ((0.62 + 0.38 * N.y + 0.10 * abs(N.x)) * (0.12 + 0.88 * sky)) + LtGnd * (0.42 - 0.20 * N.y);
    vec3 lamp = vec3(1.0, 0.44, 0.12) * (color.a * color.a * (LtNight > 0.5 ? 0.42 : 1.6 - 1.2 * sky));
    vec3 lit = alb * (amb + LtSun * (nl * sun) + lamp) * lt_lin(vec3(color.r)).r;
    if (t > 13.5 && t < 14.5) lit = max(lit, alb * 1.4 / LtExpo);
    if (BoomCol.r > 0.0) {
        vec3 bl = BoomAt.xyz - wpos;
        float bk = max(1.0 - length(bl) / BoomAt.w, 0.0);
        lit += alb * BoomCol * (1.5 / LtExpo * bk * bk * (0.35 + 0.65 * max(dot(N, normalize(bl)), 0.0)));
    }
    float k = clamp((d - FogRange.x) / (FogRange.y - FogRange.x), 0.0, 1.0);
    k = k * k * (3.0 - 2.0 * k);
    gl_FragColor = vec4(lt_view(lt_air(lit, vdir, k * 0.96)), 1.0);
}
