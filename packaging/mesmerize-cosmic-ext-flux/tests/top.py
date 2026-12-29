# top.py SECONDS: the programs that use the processor most in that time
import os,sys,time
def s():
    o={}
    for p in filter(str.isdigit,os.listdir('/proc')):
        try: x=open(f'/proc/{p}/stat').read(); r=x.rsplit(')',1); f=r[1].split(); o[p]=(r[0].split('(',1)[1],int(f[11])+int(f[12]))
        except OSError: pass
    return o
a=s(); time.sleep(float(sys.argv[1])); b=s(); t=float(sys.argv[1])
l=sorted(((b[p][1]-a.get(p,(0,b[p][1]))[1],b[p][0]) for p in b),reverse=True)[:7]
print('   ',', '.join(f'{n} {v/t:.0f}%' for v,n in l))
