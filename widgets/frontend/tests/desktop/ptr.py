# ptr.py: reads lines from stdin: "at X Y", "down [n]", "up [n]", "glide X Y SECONDS", "key NAME", "hold NAME"/"let NAME", "type TEXT", "wait S"
import ctypes as c,os,sys,time
x=c.CDLL('libX11.so.6');t=c.CDLL('libXtst.so.6');x.XOpenDisplay.restype=c.c_void_p;x.XStringToKeysym.restype=c.c_ulong
d=c.c_void_p(x.XOpenDisplay((':'+os.environ['XN']).encode()));p=[5,5]
def fl(): x.XFlush(d)
def at(X,Y): t.XTestFakeMotionEvent(d,-1,int(X),int(Y),0);fl();p[:]=[X,Y]
def key(n,down): t.XTestFakeKeyEvent(d,x.XKeysymToKeycode(d,c.c_ulong(x.XStringToKeysym(n.encode()))),down,0);fl();time.sleep(.03)
for l in sys.stdin:
    w=l.split()
    if not w or w[0][0]=='#': continue
    if w[0]=='at': at(float(w[1])-2,float(w[2]));time.sleep(.05);at(float(w[1]),float(w[2]));time.sleep(.15)
    elif w[0] in('down','up'): t.XTestFakeButtonEvent(d,int((w+[1])[1]),w[0]=='down',0);fl();time.sleep(.12)
    elif w[0]=='click': t.XTestFakeButtonEvent(d,int((w+[1])[1]),1,0);fl();time.sleep(.08);t.XTestFakeButtonEvent(d,int((w+[1])[1]),0,0);fl();time.sleep(.3)
    elif w[0]=='glide':
        X,Y,s=map(float,w[1:4]);a=list(p);b=time.time()
        while (k:=(time.time()-b)/s)<1: k=k*k*(3-2*k);at(a[0]+(X-a[0])*k,a[1]+(Y-a[1])*k);time.sleep(1/120)
        at(X,Y);time.sleep(.1)
    elif w[0]=='key': key(w[1],1);key(w[1],0);time.sleep(.2)
    elif w[0]=='hold': key(w[1],1)
    elif w[0]=='let': key(w[1],0)
    elif w[0]=='type':
        for ch in l.strip()[5:]:
            n={' ':'space',',':'comma','.':'period','-':'minus'}.get(ch,ch)
            if ch.isupper(): key('Shift_L',1)
            key(n,1);key(n,0)
            if ch.isupper(): key('Shift_L',0)
        time.sleep(.2)
    elif w[0]=='wait': time.sleep(float(w[1]))
    elif w[0]=='touch': open(w[1],'w').close()
