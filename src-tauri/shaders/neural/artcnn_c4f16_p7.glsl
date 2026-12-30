
vec3 merge_luma_bt709(float y, vec3 rgb) {
  float y0 = dot(rgb, vec3(0.2126, 0.7152, 0.0722));
  float cb = (rgb.b - y0) / 1.8556;
  float cr = (rgb.r - y0) / 1.5748;
  return clamp(vec3(
    y + 1.5748 * cr,
    y - 0.187324 * cb - 0.468124 * cr,
    y + 1.8556 * cb
  ), 0.0, 1.0);
}

void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  ivec2 lp = clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1);
  float y = clamp(texelFetch(u_t1, lp, 0)[k], 0.0, 1.0);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 rgb = texture(u_t0, uv_s).rgb;
  u_o0 = vec4(merge_luma_bt709(y, rgb), 1.0);
}
