// samples: 6
// Drops of glass that melt into each other and part.
vec3 at(int i,float t){ float a=float(i)*2.399+1.; float n=1.+float(i%2); float s=i%3==0?-1.:1.; return vec3(1.15*sin(TAU*t*s+a)+.35*cos(TAU*t*n+a*2.),.55*cos(TAU*t*s+a*1.7)+.14*sin(TAU*t*n+a),.55*sin(TAU*t+a*3.)); }
vec3 C[7]; float R[7]; float map(vec3 p){ float d=9.; for(int i=0;i<7;i++){ float e=length(p-C[i])-R[i]; float h=clamp(.5+.5*(d-e)/.32,0.,1.); d=mix(d,e,h)-.32*h*(1.-h); } return d; }
vec3 normal(vec3 p){ const vec2 e=vec2(.0012,-.0012); return normalize(e.xyy*map(p+e.xyy)+e.yyx*map(p+e.yyx)+e.yxy*map(p+e.yxy)+e.xxx*map(p+e.xxx)); }
vec3 back(vec3 d,float t){ vec2 q=d.xy/max(.35,abs(d.z)); vec2 c=turn(t,.35); float n=noise(vec4(q*.8,c)),m=noise(vec4(q*1.3+5.,c)); vec3 k=mix(vec3(.012,.020,.055),vec3(.035,.085,.17),smoothstep(-.8,.9,q.y+n*.7)); k+=vec3(.75,.24,.34)*.30*exp(-3.2*length(q-vec2(-1.05+.2*n,-.35+.2*m))); k+=vec3(.10,.50,.62)*.42*exp(-2.6*length(q-vec2(1.0+.2*m,.45+.2*n))); k+=vec3(.42,.22,.85)*.26*exp(-2.6*length(q-vec2(.05,-.85+.2*n))); return k; }
vec3 lamps(vec3 d,float t){ vec3 k=back(d,t); float a=smoothstep(.90,.97,dot(d,normalize(vec3(-.45,.85,-.35)))); k+=vec3(1.,.95,.9)*a*2.6; k+=vec3(.5,.75,1.)*smoothstep(.93,.985,dot(d,normalize(vec3(.85,.25,-.45))))*1.7; return k+vec3(.25,.3,.42)*pow(max(0.,1.-abs(d.y-.12)),14.)*.35; }
float across(vec3 x,vec3 r){ float s=.004; for(int i=0;i<56;i++){ float h=-map(x+r*s); if(h<.0006||s>3.) break; s+=max(h*.9,.002); } return s; }
vec3 leave(vec3 x,vec3 r,float ior,out float deep){ float s=across(x,r); x+=r*s; deep=s; vec3 u=-normal(x),g=refract(r,u,ior); if(dot(g,g)>.01) return g; r=reflect(r,u); x+=u*.004; s=across(x,r); x+=r*s; deep+=s; u=-normal(x); g=refract(r,u,ior); return dot(g,g)>.01?g:reflect(r,u); }
vec3 scene(vec2 p,float t){ for(int i=0;i<7;i++){ C[i]=at(i,t); R[i]=.27+.13*hash1(uint(i)*77U+4U); } vec3 o=vec3(0,0,-3.6),d=normalize(vec3(p,2.35)); float z=2.2,near=1.; for(int i=0;i<90&&near>.0006&&z<6.;i++){ near=map(o+d*z); z+=near*.9; } vec3 k=back(d,t); if(near<.001){
  vec3 q=o+d*z,n=normal(q); float f=.04+.96*pow(1.-max(dot(n,-d),0.),5.); k=lamps(reflect(d,n),t)*f; vec3 through=vec3(0);
  for(int c=0;c<3;c++){ float ior=1.30+.022*float(c); vec3 r=refract(d,n,1./ior),x=q-n*.004; float deep; r=leave(x,r,ior,deep); vec3 tint=exp(-deep*vec3(.42,.20,.12)); through+=lamps(r,t)*tint*vec3(c==0,c==1,c==2); }
  k+=through*(1.-f)*1.12; k+=vec3(.55,.75,1.)*pow(1.-max(dot(n,-d),0.),3.)*.16; }
  return film(pow(k,vec3(1.2))*.95); }
