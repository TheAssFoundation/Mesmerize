// What the scenes share. Written for Mesmerize, CC0-1.0.
uniform float t; uniform vec2 size,jitter; out vec4 col;
const float TAU=6.28318530718;
float hash1(uint n){ n=(n<<13U)^n; n=n*(n*n*15731U+789221U)+1376312589U; n^=n>>15; n*=2246822519U; n^=n>>13; return float(n>>8)/16777216.; }
uint mixi(ivec4 p){ uvec4 q=uvec4(p)*uvec4(1597334673U,3812015801U,2798796415U,1979697957U); return q.x^q.y^q.z^q.w; }
float hash(vec2 p){ return hash1(mixi(ivec4(ivec2(floor(p)),7,3))); }
vec2 hash2(vec2 p){ return vec2(hash(p),hash(p+vec2(127,311))); }
// smooth noise in four dimensions, about -1 to 1; two of them usually are a circle in time, which closes the loop
float noise(vec4 p){ ivec4 i=ivec4(floor(p)); vec4 f=fract(p); f=f*f*f*(f*(f*6.-15.)+10.); float r=0.; for(int k=0;k<16;k++){ ivec4 o=ivec4(k&1,k>>1&1,k>>2&1,k>>3&1); vec4 w=mix(1.-f,f,vec4(o)); r+=w.x*w.y*w.z*w.w*hash1(mixi(i+o)); } return 2.*r-1.; }
float noise3(vec3 p){ ivec3 i=ivec3(floor(p)); vec3 f=fract(p); f=f*f*(3.-2.*f); float r=0.; for(int k=0;k<8;k++){ ivec3 o=ivec3(k&1,k>>1&1,k>>2&1); vec3 w=mix(1.-f,f,vec3(o)); r+=w.x*w.y*w.z*hash1(mixi(ivec4(i+o,5))); } return 2.*r-1.; }
// a circle around the middle of a cell: on the lines between cells the noise stands still for a moment
vec2 turn(float t,float r){ return .5+r*vec2(cos(TAU*t),sin(TAU*t)); }
mat2 rot(float a){ float c=cos(a),s=sin(a); return mat2(c,-s,s,c); }
float fbm(vec2 p,vec2 c,int n){ float a=.5,r=0.; for(int i=0;i<n;i++){ r+=a*noise(vec4(p,c+float(i)*7.3)); p=rot(.6)*p*2.03; a*=.5; } return r; }
float fbm3(vec3 p,int n){ float a=.5,r=0.; for(int i=0;i<n;i++){ r+=a*noise3(p); p.xy=rot(.7)*p.xy; p.yz=rot(.5)*p.yz; p=p*2.03+3.1; a*=.5; } return r; }
vec3 film(vec3 c){ return (c*(2.51*c+.03))/(c*(2.43*c+.59)+.14); }
