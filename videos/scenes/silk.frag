// samples: 6, seconds: 16
// Folds of silk, lit from the side.
float cloth(vec2 p,vec2 c){ vec2 q=vec2(noise(vec4(p*.55,c)),noise(vec4(p*.55+9.,c))); p=rot(.5)*p+q*.9; float f=noise(vec4(p.x*.5,p.y*1.5,c*.9+3.)); return sin(p.y*3.2+f*3.6+q.x*2.)*.32+sin(p.y*6.7-f*5.+q.y*4.)*.09+f*.35; }
vec3 scene(vec2 p,float t){ vec2 c=turn(t,.42); p*=1.15; const vec2 e=vec2(.004,0); float h=cloth(p,c); vec3 n=normalize(vec3(cloth(p-e,c)-cloth(p+e,c),cloth(p-e.yx,c)-cloth(p+e.yx,c),.011));
  vec3 l=normalize(vec3(-.55,.65,.5)),l2=normalize(vec3(.8,-.25,.45)),v=vec3(0,0,1); vec3 along=normalize(cross(n,vec3(.88,.47,0)));
  float d=max(dot(n,l),0.),b=max(dot(n,l2),0.); float th=dot(along,normalize(l+v)); float s=pow(sqrt(max(1.-th*th,0.)),60.),th2=dot(along,normalize(l2+v)),s2=pow(sqrt(max(1.-th2*th2,0.)),35.);
  float m=smoothstep(-.6,.8,h+p.x*.25); vec3 base=mix(vec3(.05,.012,.13),vec3(.30,.03,.20),m); vec3 k=base*(.10+1.1*d)+vec3(.02,.05,.16)*b; k+=mix(vec3(.55,.30,.75),vec3(1.,.62,.42),m)*s*d*.55+vec3(.10,.22,.55)*s2*b*.35;
  float f=pow(1.-n.z,3.); k+=vec3(.10,.05,.22)*f*.6; k*=.55+.6*smoothstep(-.6,.5,h); k*=1.-.22*dot(p,p)*.35; k=pow(k,vec3(1.18))*1.05; return film(k); }
