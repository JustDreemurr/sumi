
vec3 yuv2rgb_bt601(float y, vec2 uv_c) {
  return clamp(vec3(
    y - 0.00093 * uv_c.x + 1.401687 * uv_c.y,
    y - 0.3437  * uv_c.x - 0.71417  * uv_c.y,
    y + 1.77216 * uv_c.x + 0.00099  * uv_c.y
  ), 0.0, 1.0);
}
vec2 rgb2uv_bt601(vec3 c) {
  return vec2(dot(c, vec3(-0.169, -0.331, 0.5)), dot(c, vec3(0.5, -0.419, -0.081)));
}

void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  int k = (p.x & 1) + 2 * (p.y & 1);
  vec2 uv_s = (vec2(p) + 0.5) / u_dstSize;
  vec3 rgb = texture(u_t0, uv_s).rgb;
  float y = dot(rgb, vec3(0.299, 0.587, 0.114));
  vec2 uvc = rgb2uv_bt601(rgb);
  float delta = texelFetch(u_t1, clamp(p / 2, ivec2(0), textureSize(u_t1, 0) - 1), 0)[k];
  u_o0 = vec4(yuv2rgb_bt601(clamp(y + delta, 0.0, 1.0), uvc), 1.0);
}
