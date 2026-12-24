// Reaction and diffusion of two substances (Gray and Scott). Edit and save while the program runs.
// SHOW is defined for the shader that draws, otherwise this is one step of the simulation.
in vec2 uv; out vec4 o; uniform sampler2D T; uniform float feed, kill; uniform vec4 brush; // brush: x, y, radius in cells, on/off

vec4 at(ivec2 d){ ivec2 s = textureSize(T,0); return texelFetch(T, (ivec2(uv*vec2(s)) + d + s) % s, 0); }

#ifdef SHOW
void main(){
  float v = at(ivec2(0)).y, dx = at(ivec2(1,0)).y - at(ivec2(-1,0)).y, dy = at(ivec2(0,1)).y - at(ivec2(0,-1)).y;
  vec3 n = normalize(vec3(-dx, -dy, 0.12));
  vec3 c = mix(vec3(0.05,0.10,0.18), vec3(0.95,0.75,0.35), smoothstep(0.05, 0.35, v));
  o = vec4(c*(0.35 + 0.75*max(dot(n, normalize(vec3(-1,1,1.5))), 0.)), 1);
}
#else
void main(){
  vec2 c = at(ivec2(0)).xy;
  vec2 lap = 0.2 *(at(ivec2(1,0)) + at(ivec2(-1,0)) + at(ivec2(0,1)) + at(ivec2(0,-1))).xy
           + 0.05*(at(ivec2(1,1)) + at(ivec2(-1,1)) + at(ivec2(1,-1)) + at(ivec2(-1,-1))).xy - c;
  float r = c.x*c.y*c.y;
  c += vec2(1.0, 0.5)*lap + vec2(-r + feed*(1.-c.x), r - (kill+feed)*c.y);
  if(brush.w > 0. && distance(uv*vec2(textureSize(T,0)), brush.xy) < brush.z) c.y = 0.5;
  o = vec4(c, 0, 1);
}
#endif
