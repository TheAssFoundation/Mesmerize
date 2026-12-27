// samples: 6
// Northern lights over a lake.
float ridge(float x,float s){ float a=.5,r=0.; x+=s*13.; for(int i=0;i<7;i++){ r+=a*abs(noise3(vec3(x,s*3.,1.))); x=x*2.1+1.7; a*=.48; } return r; }
vec3 light(vec3 d,vec2 c){ vec3 k=vec3(0); if(d.y<.015) return k; float j=hash1(floatBitsToUint(d.x)^floatBitsToUint(d.y)*31U);
  for(int i=0;i<56;i++){ float h=1.2+(float(i)+j)*.045; vec3 q=d*h/(d.y+.12); vec2 g=q.xz*.42; g+=.55*vec2(noise(vec4(g*.8,c)),noise(vec4(g*.8+4.,c)))+.16*vec2(noise(vec4(g*2.6,c*1.6)),0);
    float s=noise(vec4(g.x*1.1,g.y*.45,c*.8+2.)); float band=pow(max(0.,1.-abs(s)*3.1),7.); float rays=.55+.45*noise(vec4(g.x*17.,g.y*3.,c*2.4)); float up=(h-1.2)/2.52; float glow=exp(-up*2.6)*smoothstep(0.,.07,up);
    vec3 tint=mix(vec3(.10,1.,.48),vec3(.30,.35,1.),smoothstep(.10,.55,up)); tint=mix(tint,vec3(.95,.22,.65),smoothstep(.5,1.,up)); k+=band*rays*glow*tint; }
  return k*.085*smoothstep(.015,.22,d.y); }
vec3 stars(vec3 d,float t){ vec3 k=vec3(0); vec2 u=vec2(atan(d.x,d.z),d.y)*62.; for(int l=0;l<2;l++){ vec2 i=floor(u),f=fract(u)-.5; float h=hash(i+float(l)*50.); if(h>.80){ vec2 o=(hash2(i+float(l)*9.)-.5)*.7; float r=length(f-o),m=pow((h-.80)*5.,3.); float w=.75+.25*sin(TAU*(t*floor(2.+h*60.-48.)+h*9.)); k+=mix(vec3(.7,.8,1.),vec3(1.,.86,.7),hash(i+3.))*m*w*exp(-r*r*900.)*1.6; } u=u*1.7+11.; } return k; }
vec3 sky(vec3 d,vec2 c,float t){ float y=max(d.y,0.); vec3 k=mix(vec3(.012,.030,.055),vec3(.002,.004,.014),pow(y,.45)); return k+light(d,c)+stars(d,t)*smoothstep(0.,.15,y); }
vec3 land(vec3 d,vec2 c,float t){ float a=atan(d.x,d.z); float far=.015+.20*ridge(a*2.2,1.),near=.0+.115*ridge(a*4.6,2.)+.02*abs(a); vec3 k=sky(d,c,t);
  float w=.0008; k=mix(k,vec3(.008,.017,.026)+vec3(.006,.02,.02)*smoothstep(.0,.2,d.y),smoothstep(w,-w,d.y-far)); float tree=near+.010*abs(noise3(vec3(a*230.,1.,2.)))+.006*abs(noise3(vec3(a*620.,4.,2.))); return mix(k,vec3(.0012,.0028,.004),smoothstep(w,-w,d.y-tree)); }
vec3 scene(vec2 p,float t){ vec2 c=turn(t,.55); vec3 d=normalize(vec3(p.x,p.y+.42,1.55)); if(d.y>0.) return film(land(d,c,t)*1.5);
  // the lake
  float z=.5/max(-d.y,.0015); vec2 w=vec2(d.x,d.z)*z; float fade=exp(-z*.05); vec2 n=vec2(0); for(int i=0;i<5;i++){ float s=2.2*pow(1.8,float(i)); n+=vec2(noise(vec4(w*s*vec2(.6,1.),c*1.5+float(i))),noise(vec4(w*s*vec2(.6,1.)+20.,c*1.5+float(i))))/(1.+float(i)); }
  n*=.016*fade; vec3 r=normalize(vec3(d.x+n.x,-d.y+abs(n.y)*.7+.001,d.z)); float f=.35+.6*pow(1.-max(-d.y,0.),6.); return film((land(r,c,t)*f*.8+vec3(.001,.003,.006))*1.5); }
