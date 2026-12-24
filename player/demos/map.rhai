// a height map of 16 million values, computed and drawn on the GPU without triangles; F: fly
let gui = panel("Map", 250);
gui.slider("height", 2.5, 0.2, 6);
gui.slider("contours", 0, 0, 0.2);
gui.slider("sea level", 0.1, 0, 0.6);
gui.slider("somewhere else", 0, 0, 50);
gui.label("F: fly, arrows move");
background(0x9DB4CC);
let cam = camera();
cam.persp = true;
cam.fov = 0.9;
cam.look([0.6, -0.8, 0.45], [0, 0, 1]);
cam.fit([-10, -10, 0], [10, 10, 3]);
cam.zoom = cam.zoom * 0.55;

// mountains where the coarse waves are high, 10 octaves
let f = field(4096, [-10, -10, 20, 20], `
float h(ivec2 p){ uint a=uint(p.x)*0x9E3779B1u^uint(p.y)*0x85EBCA77u; a^=a>>15; a*=0x2C1B3C6Du; a^=a>>12; return float(a&0xFFFFu)/65535.; }
float noise(vec2 x){ vec2 g=floor(x), f=x-g; ivec2 i=ivec2(g); f=f*f*(3.-2.*f); return mix(mix(h(i),h(i+ivec2(1,0)),f.x),mix(h(i+ivec2(0,1)),h(i+1),f.x),f.y); }
float f(vec2 p){ vec2 x=(p+10.)*.3+U[0].x; float a=.5, s=0.; for(int i=0;i<10;i++){ float r=1.-abs(2.*noise(x)-1.); s+=a*r*r; a*=.45*min(.4+s,1.); x=vec2(1.6*x.x+1.2*x.y+7.,-1.2*x.x+1.6*x.y+3.); } return max(s,U[0].y); }`);
f.relief(-0.05);
f.colors("terrain", 0, 1);
f.set("height", "height");
f.set("contours", "contours");
f.set("u0", "somewhere_else");
f.set("u1", "sea_level");
