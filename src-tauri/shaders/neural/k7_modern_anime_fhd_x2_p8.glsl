void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  vec3 origin = texelFetch(u_t0, lp, 0).rgb;
  vec3 delta = vec3(
    texelFetch(u_t1, lp, 0)[k],
    texelFetch(u_t2, lp, 0)[k],
    texelFetch(u_t3, lp, 0)[k]
  );
  u_o0 = vec4(clamp(origin + delta, 0.0, 1.0), 1.0);
}
