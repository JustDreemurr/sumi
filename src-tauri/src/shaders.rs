pub use crate::models::CNN;

pub const VERTEX: &str = r#"#version 330 core
out vec2 uv;
void main(){
 uv=vec2((gl_VertexID<<1)&2,gl_VertexID&2);
 gl_Position=vec4(uv*2.-1.,0,1);
}
"#;

pub const HEADER: &str = r#"#version 330 core
in vec2 uv;
out vec4 color;
uniform sampler2D src, original;
uniform float strength,sharp,split;
uniform int mode;
"#;

pub const SHUFFLE: &str = r#"
void main(){
 ivec2 p=ivec2(gl_FragCoord.xy);
 float delta=texelFetch(src,p/2,0)[(p.x&1)+2*(p.y&1)];
 color=vec4(clamp(texture(original,uv).rgb+delta,0.,1.),1.);
}
"#;

pub const EFFECT_SHADER: &str = r#"
uniform float paramB,paramC,ARStrength,sharpness,contrast,blackLevel,brightBoost,saturation,luminance,targetGamma,monitorGamma,r,g,b;
float weight(float x){
 x=abs(x);
 if(mode==8){x=max(x*3.14159265,.00001);return 3.*sin(x)*sin(x/3.)/(x*x);}
 float B=paramB,C=paramC;
 if(x<1.)return ((12.-9.*B-6.*C)*x*x*x+(-18.+12.*B+6.*C)*x*x+6.-2.*B)/6.;
 return ((-B-6.*C)*x*x*x+(6.*B+30.*C)*x*x+(-12.*B-48.*C)*x+8.*B+24.*C)/6.;
}
vec3 resample(vec2 size){
 vec2 p=uv*size-.5,f=fract(p);
 vec3 c=vec3(0.),lo=vec3(1.),hi=vec3(0.);
 int radius=mode==8?3:2;
 float total=0.;
 for(int j=1-radius;j<=radius;j++)for(int i=1-radius;i<=radius;i++){
  float w=weight(float(i)-f.x)*weight(float(j)-f.y);
  vec3 v=texture(src,(floor(p)+vec2(i,j)+.5)/size).rgb;
  c+=w*v;total+=w;
  if(i>=0&&i<=1&&j>=0&&j<=1){lo=min(lo,v);hi=max(hi,v);}
 }
 c/=total;
 return mode==8?mix(c,clamp(c,lo,hi),ARStrength):c;
}
void main(){
 vec3 c=texture(src,uv).rgb;
 vec2 size=vec2(textureSize(src,0));
 if(mode==4){
  vec3 a=textureOffset(src,uv,ivec2(-1,0)).rgb,t=textureOffset(src,uv,ivec2(1,0)).rgb;
  vec3 d=textureOffset(src,uv,ivec2(0,-1)).rgb,e=textureOffset(src,uv,ivec2(0,1)).rgb;
  float lo=min(c.g,min(min(a.g,t.g),min(d.g,e.g)));
  float hi=max(c.g,max(max(a.g,t.g),max(d.g,e.g)));
  float w=-sqrt(clamp(min(lo,1.-hi)/max(hi,.0001),0.,1.))/mix(8.,5.,sharpness);
  c=(c+w*(a+t+d+e))/(1.+4.*w);
 }else if(mode==5||mode==8)c=resample(size);
 else if(mode==6)c=texture(src,(floor(uv*size)+.5)/size).rgb;
 else if(mode==9){
  c=clamp(mix(vec3(max(max(c.r,c.g),c.b)),c,saturation)*luminance,0.,1.);
  c=clamp((c-.5)*contrast+.5+brightBoost,0.,1.);
  c=clamp((c-blackLevel)/max(1.-blackLevel,.00001),0.,1.);
  c=pow(c,vec3(targetGamma/monitorGamma))*vec3(r,g,b);
 }
 color=vec4(clamp(c,0.,1.),1.);
}
"#;

pub const DISPLAY_SHADER: &str = r#"
void main(){
 vec2 q=vec2(uv.x,1.-uv.y);
 color=vec4(mix(texture(original,q).rgb,texture(src,q).rgb,q.x<split?0.:strength),1.);
 if(split>0. && split<1. && abs(q.x-split)<fwidth(q.x))color=vec4(.55,.96,.83,1.);
}
"#;

pub const OSD_VERTEX: &str = r#"#version 330 core
uniform vec4 rect; // x, y, w, h in NDC-ready pixel coords via viewport
uniform vec2 viewport;
out vec2 v_uv;
void main(){
 vec2 corners[4] = vec2[](vec2(0.,0.), vec2(1.,0.), vec2(0.,1.), vec2(1.,1.));
 vec2 c = corners[gl_VertexID];
 v_uv = c;
 vec2 px = rect.xy + c * rect.zw;
 vec2 ndc = (px / viewport) * 2.0 - 1.0;
 gl_Position = vec4(ndc.x, -ndc.y, 0.0, 1.0);
}
"#;

pub const OSD_FRAGMENT: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 color;
uniform sampler2D osdTex;
uniform float alpha;
void main(){
 vec4 t = texture(osdTex, v_uv);
 color = vec4(t.rgb, t.a * alpha);
}
"#;
