# perf-live.py SECONDS: processor and graphics card on the running desktop, during fades (two videos open) and between them. Only reads.
import os,sys,time,glob,subprocess
def pid(n):
    for p in filter(str.isdigit,os.listdir('/proc')):
        try:
            if os.readlink(f'/proc/{p}/exe').startswith(n): return p
        except OSError: pass
        try:
            if open(f'/proc/{p}/comm').read().strip()==os.path.basename(n)[:15] and os.stat(f'/proc/{p}').st_uid==os.getuid(): return p
        except OSError: pass
P={'flux':pid('/usr/bin/cosmic-ext-flux-daemon'),'compositor':pid('/usr/bin/cosmic-comp')}
print(P)
dev=[d for d in glob.glob('/sys/class/drm/card?/device') if os.path.exists(d+'/gpu_busy_percent')]
dev=max(dev,key=lambda d:int(open(d+'/mem_info_vram_total').read()))
hw=glob.glob(dev+'/hwmon/hwmon*')[0]
def rd(f):
    try: return int(open(f).read())
    except Exception: return None
def cpu(p):
    s=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split(); return (int(s[11])+int(s[12]))/os.sysconf('SC_CLK_TCK')
def eng(p):
    o={};seen=set()
    try:
        for f in os.listdir(f'/proc/{p}/fdinfo'):
            try: d=dict(l.split(':',1) for l in open(f'/proc/{p}/fdinfo/{f}').read().splitlines() if ':' in l)
            except OSError: continue
            i=d.get('drm-client-id')
            if not i or (d.get('drm-pdev'),i) in seen: continue
            seen.add((d.get('drm-pdev'),i))
            for k,v in d.items():
                if k.startswith('drm-engine-') and 'ns' in v: o[k[11:]]=o.get(k[11:],0)+int(v.split()[0])
    except OSError as e: o['unreadable']=0
    return o
def snap():
    r={'t':time.time(),'n':len(os.listdir(f"/proc/{P['flux']}/task")),'busy':rd(dev+'/gpu_busy_percent'),'W':rd(hw+'/power1_average') or rd(hw+'/power1_input'),'vram':rd(dev+'/mem_info_vram_used')}
    for n,p in P.items():
        r[n]=cpu(p); r[n+'_e']=eng(p)
    return r
S={'fade':[], 'between':[]}; a=snap(); end=time.time()+float(sys.argv[1]); fades=0; was=False
while time.time()<end:
    time.sleep(.2); b=snap()
    k='fade' if a['n']>=19 and b['n']>=19 else 'between' if a['n']<=16 and b['n']<=16 else None
    if (b['n']>=19) and not was: fades+=1
    was=b['n']>=19
    if k: S[k].append((a,b))
    a=b
print('fades seen',fades)
for k,l in S.items():
    if not l: continue
    T=sum(b['t']-a['t'] for a,b in l); print(f'== {k}: {T:.1f} s')
    for n in P:
        s=f"{n}: {100*sum(b[n]-a[n] for a,b in l)/T:.1f} % of a processor thread"
        for e in sorted({e for _,b in l for e in b[n+'_e']}):
            v=100*sum(max(0,b[n+'_e'].get(e,0)-a[n+'_e'].get(e,0)) for a,b in l)/T/1e9
            if v>.05 or e=='unreadable': s+=f", card {e} {v:.1f} %"
        print(s)
    m=lambda q:[b[q] for _,b in l if b[q] is not None]
    for q,d,u in (('busy',1,'% card busy'),('W',1e6,'W'),('vram',2**20,'MiB card memory')):
        v=m(q)
        if v: print(f'{sum(v)/len(v)/d:.1f} {u} (highest {max(v)/d:.1f})')
