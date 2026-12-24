#!/usr/bin/env python3
"""Paints the Game Boy's textures from the 3D model "Game Boy Color" by wikiti (CC-BY 4.0,
https://sketchfab.com/3d-models/game-boy-color-03c6fe28d45244d2acd55486e3cfee19).

  cargo test --release -- --ignored write_mesh      writes assets/body.txt, the mod's own mesh
  python3 -I bake.py MODEL_FOLDER                   writes body.bin, rough.bin, normal.bin, lens.bin next to this file

body.bin    512x512x4: red, green, blue of what isn't shell, and how much shell colour to add (128 = once)
rough.bin   512x512x1: how rough the surface is
normal.bin  512x512x3: the detail of the model that the mod's mesh doesn't have
lens.bin    512x1024x3, run-length packed (count, r, g, b): the print on the lens, without the LCD
"""
import os, sys
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
import numpy as np
from PIL import Image
import dae, view
W,L,T=.0789,.1335,.022; N=512; SS=3
FU=W/L; BACK=(.600,.0,.390); SIDE=(.610,.680,.370,.060)
LENS=dict(w=.0668,h=.0580,top=.00530,x=-.00012)   # phoneswap::LENS_*
K=.1335/226.06; MID=(-112.467+113.593)/2; CX=-.561023/1000/K
_,parts=dae.load()
low=np.loadtxt(HERE+'/body.txt').reshape(-1,3,8)
def window(back,w,h,x0,x1,z0,z1,skip=()):
    "the model seen straight on; window in metres of the mod's mesh; w x h texels, averaged from SSxSS"
    ax=((-1,0,0),(0,1,0),(0,0,-1)) if back else ((1,0,0),(0,1,0),(0,0,1))
    c=-CX if back else CX
    # one scale for both directions, so draw to the finer one and shrink
    s=max(w/(x1-x0),h/(z1-z0))*SS; H=int(round((z1-z0)*s))
    return view.draw(parts,ax,(x0/K+c,z0/K+MID),(x1/K+c,z1/K+MID),H,skip)
def shrink(a,w,h):
    f=lambda c: np.asarray(Image.fromarray(c.astype(np.float32),'F').resize((w,h),Image.BOX))
    return f(a) if a.ndim==2 else np.stack([f(a[...,k]) for k in range(a.shape[2])],-1)
def spread(a,known,n=40):
    "fills what's outside with its neighbours"
    a=a.copy(); known=known.copy()
    for _ in range(n):
        s=np.zeros_like(a); c=np.zeros(known.shape)
        for dy,dx in ((0,1),(0,-1),(1,0),(-1,0)):
            k=np.roll(known,(dy,dx),(0,1)); s+=np.roll(a,(dy,dx),(0,1))*k[...,None]; c+=k
        new=~known&(c>0); a[new]=s[new]/c[new][:,None]; known|=new
    return a
def low_normals(back,w,h,x0,x1,z0,z1):
    "normals of the mod's mesh in the same window (view space: right, up, toward the viewer)"
    q=low.copy(); P,Nn=q[...,:3],q[...,3:6]
    A=np.array(((-1,0,0),(0,0,1),(0,1,0)) if back else ((1,0,0),(0,0,1),(0,-1,0)),float)
    p,n=P@A.T,Nn@A.T; Z=np.full((h,w),-9.); out=np.zeros((h,w,3)); out[...,2]=1
    for t in range(len(p)):
        a=p[t]; x=(a[:,0]-x0)/(x1-x0)*w-.5; y=(z1-a[:,1])/(z1-z0)*h-.5; d=(x[1]-x[0])*(y[2]-y[0])-(x[2]-x[0])*(y[1]-y[0])
        if d>-1e-9: continue
        i0,i1,j0,j1=max(int(np.ceil(x.min())),0),min(int(x.max()),w-1),max(int(np.ceil(y.min())),0),min(int(y.max()),h-1)
        if i0>i1 or j0>j1: continue
        X,Y=np.meshgrid(np.arange(i0,i1+1),np.arange(j0,j1+1))
        b1=((X-x[0])*(y[2]-y[0])-(x[2]-x[0])*(Y-y[0]))/d; b2=((x[1]-x[0])*(Y-y[0])-(X-x[0])*(y[1]-y[0]))/d; b0=1-b1-b2
        z=b0*a[0,2]+b1*a[1,2]+b2*a[2,2]; s=np.s_[j0:j1+1,i0:i1+1]; ok=(b0>=-1e-6)&(b1>=-1e-6)&(b2>=-1e-6)&(z>Z[s])
        v=b0[...,None]*n[t,0]+b1[...,None]*n[t,1]+b2[...,None]*n[t,2]
        Z[s]=np.where(ok,z,Z[s]); out[s]=np.where(ok[...,None],v,out[s])
    return out/np.linalg.norm(out,axis=2,keepdims=True)
def base_colour(d):
    m=(d['mat']==0)&(d['ao']>.9); return np.median(d['rgb'][m],0)
def split(rgb,mat,ao,base):
    "shell share and the rest: the shell's colour is what is as teal as the clean shell"
    teal=lambda c:(c[...,1]+c[...,2])/2-c[...,0]
    lum=np.where(mat==0,np.clip(teal(rgb)/teal(base),0,1.2),0); rest=np.clip(rgb-lum[...,None]*base,0,1)*np.where(mat==0,.6,1)[...,None]
    lum=np.where(lum>.55,1-(1-lum)*.6,lum)   # a little less worn than the model
    shade=np.clip(ao,0,1)**.8
    return np.concatenate([rest*shade[...,None],(lum*shade)[...,None]],-1)
body=np.zeros((N,N,4)); norm=np.zeros((N,N,3)); norm[...,2]=1; rough=np.full((N,N),.5)
def put(back,at,x0,x1,z0,z1,skip=()):
    u0,v0,uw,vh=at; X0,Y0,X1,Y1=[int(np.floor(c*N)) if i<2 else int(np.ceil(c*N)) for i,c in enumerate((u0,v0,u0+uw,v0+vh))]
    # the window that these whole texels cover
    fx=lambda u:x0+(u/N-u0)/uw*(x1-x0); fz=lambda v:z1-(v/N-v0)/vh*(z1-z0)
    w,h=X1-X0,min(Y1,N)-Y0; win=(fx(X0),fx(X1),fz(min(Y1,N)),fz(Y0))
    global base
    d=window(back,w,h,*win,skip); known=d['mat']>=0; base=base_colour(d); print('shell',(base*255).round())
    c=spread(split(d['rgb'],d['mat'],d['ao'],base),known,60); body[Y0:Y0+h,X0:X0+w]=shrink(c,w,h)
    r=spread(d['rough'][...,None],known,60)[...,0]; rough[Y0:Y0+h,X0:X0+w]=shrink(r,w,h); print('rough by material',[round(float(np.median(d['rough'][d['mat']==m])),2) for m in range(4) if (d['mat']==m).any()])
    H,Wd=known.shape; l=low_normals(back,Wd,H,*win); n=np.where(known[...,None],d['n'],l)
    t=np.zeros_like(l); t[...,0]=1; t-=l*(t*l).sum(2,keepdims=True); t/=np.linalg.norm(t,axis=2,keepdims=True)
    b=np.cross(l,t); o=np.stack([(n*t).sum(2),(n*b).sum(2),(n*l).sum(2)],-1); o[...,2]=np.clip(o[...,2],.35,1); o/=np.linalg.norm(o,axis=2,keepdims=True)
    # the outermost millimetres are rounded differently: fade to the mesh's own shape
    edge=np.clip((l[...,2]-.90)/.09,0,1)[...,None]; o=o*edge+np.array([0,0,1.])*(1-edge)
    o=shrink(o,w,h); norm[Y0:Y0+h,X0:X0+w]=o/np.linalg.norm(o,axis=2,keepdims=True)
put(False,(0,0,FU,1),-W/2,W/2,-L/2,L/2); front_base=base
put(True,(BACK[0],BACK[1],BACK[2],BACK[2]*L/W),-W/2,W/2,-L/2,L/2)
# the side: plain shell, two halves with a joint, a little dirt
rng=np.random.default_rng(7); y0,y1=int(SIDE[1]*N)-3,int((SIDE[1]+SIDE[3])*N)+4; x0,x1=int(SIDE[0]*N)-5,N
dirt=np.asarray(Image.fromarray(rng.random((6,24)).astype(np.float32),'F').resize((x1-x0,y1-y0),Image.BICUBIC))
deep=((np.arange(y0,y1)+.5)/N-SIDE[1])/SIDE[3]*T
body[y0:y1,x0:x1,:3]=0; body[y0:y1,x0:x1,3]=.94+.06*dirt
j=int(np.argmin(abs(deep-.0074))); body[y0+j,x0:x1,3]*=.42; norm[y0:y1,x0:x1]=(0,0,1)
for o,s in ((-1,-.45),(1,.45)): norm[y0+j+o,x0:x1]=np.array([0,s,1])/np.hypot(s,1)
body[int(.77*N):,int(.61*N):]=(.075,.075,.08,0); rough[int(.77*N):,int(.61*N):]=.4   # dark patch
# The buttons that other consoles have besides (body::X_CAP and so on): A and B with another letter, each in the shell
# where it goes. The letters are lines of one width with round ends, like the model's; millimetres from the middle.
arc=lambda cx,cy,rx,ry,a,b,n=14: [(cx+rx*np.cos(np.radians(t)),cy+ry*np.sin(np.radians(t))) for t in np.linspace(a,b,n)]
LETTERS={'X':[[(-1.55,2.4),(1.55,-2.4)],[(1.55,2.4),(-1.55,-2.4)]],'Y':[[(-1.65,2.4),(0,.15)],[(1.65,2.4),(0,.15),(0,-2.4)]],'Z':[[(-1.5,2.35),(1.5,2.35),(-1.5,-2.35),(1.5,-2.35)]],
 'C':[arc(.15,0,1.8,2.4,48,312,22)],'L':[[(-1.2,2.4),(-1.2,-2.4),(1.45,-2.4)]],'R':[[(-1.35,-2.4),(-1.35,2.4),(.35,2.4)]+arc(.35,1.25,1.15,1.15,90,-90)+[(-1.35,.1)],[(.25,.1),(1.5,-2.4)]]}
def lines(name,x,z,width=.53,dx=0):
    "how much of each spot (millimetres) the letter covers"
    d=np.full(x.shape,9.)
    for l in LETTERS[name]:
        for (a,b),(c,e) in zip(l,l[1:]):
            a,c=a+dx,c+dx; t=np.clip(((x-a)*(c-a)+(z-b)*(e-b))/((c-a)**2+(e-b)**2),0,1); d=np.minimum(d,np.hypot(x-a-t*(c-a),z-b-t*(e-b)))
    return np.clip((width/2-d)/abs(x[0,1]-x[0,0])+.5,0,1)
def grid(h,w,half): return np.meshgrid(((np.arange(w)+.5)/w*2-1)*half,(1-(np.arange(h)+.5)/h*2)*half)
def engrave(n,m,step,deep=.065):
    "the letter's edges in the normals"
    f=lambda a: np.asarray(Image.fromarray(a.astype(np.float32),'F').resize((a.shape[1]//2,a.shape[0]//2),Image.BOX).resize((a.shape[1],a.shape[0]),Image.BICUBIC))
    gy,gx=np.gradient(f(m)*deep,step); n=n.copy(); n[...,0]+=gx; n[...,1]-=gy; return n/np.linalg.norm(n,axis=2,keepdims=True)
def smooth(a,hole,n=1500):
    "fills a hole evenly from its rim"
    a=spread(a,~hole,60); v=a[hole]; ys,xs=np.nonzero(hole)
    for _ in range(n): v=(a[ys-1,xs]+a[ys+1,xs]+a[ys,xs-1]+a[ys,xs+1])/4; a[hole]=v
    return a
def cap(name,middle,of,at,px=54,k=1):
    "button `of` k times as large and with this letter (or its own), in the shell around `at`; px texels wide"
    half=px/2/N*L; look=lambda c,h:(window(False,px,px,c[0]-h,c[0]+h,c[1]-h,c[1]+h),(c[0]-h,c[0]+h,c[1]-h,c[1]+h))
    d,win=look(of,half/k); H,Wd=d['mat'].shape; x,z=grid(H,Wd,half/k*1000); r=np.hypot(x,z)
    old=(abs(x+.55)<2.65)&(abs(z)<3.05)&(r<3.6)   # where its own letter is
    if name is None: old[:]=False
    rgb,ro,n=smooth(d['rgb'],old),smooth(d['rough'][...,None],old)[...,0],smooth(d['n'],old); m=lines(name,x,z) if name else x*0
    rgb=rgb*(1-.22*m[...,None]); ro=ro+(.62-ro)*m; n=engrave(n/np.linalg.norm(n,axis=2,keepdims=True),m,x[0,1]-x[0,0]); l=low_normals(False,Wd,H,*win)
    e,_=look(at,half); s=np.clip((r-5.2)/1.1,0,1)[...,None]; s=s*s*(3-2*s)
    c=split(rgb,d['mat'],d['ao'],front_base)*(1-s)+split(e['rgb'],e['mat'],e['ao'],front_base)*s; ro=ro*(1-s[...,0])+e['rough']*s[...,0]
    t=np.zeros_like(l); t[...,0]=1; t-=l*(t*l).sum(2,keepdims=True); t/=np.linalg.norm(t,axis=2,keepdims=True); b=np.cross(l,t)
    o=np.stack([(n*t).sum(2),(n*b).sum(2),np.clip((n*l).sum(2),.35,1)],-1); edge=np.clip((l[...,2]-.90)/.09,0,1)[...,None]; o=o*edge+np.array([0,0,1.])*(1-edge)
    o=shrink(o*(1-s)+e['n']*s,px,px); X,Y=int(middle[0]-px/2),int(middle[1]-px/2); q=np.s_[Y:Y+px,X:X+px]; body[q]=shrink(c,px,px); rough[q]=shrink(ro,px,px); norm[q]=o/np.linalg.norm(o,axis=2,keepdims=True)
    return np.median(rgb[(r<4)&~old],0),float(np.median(ro[(r<4)&~old]))
ABTN,BBTN,LITTLE=(.02870,-.01950),(.01453,-.02446),.0036/.00452
tone,rub=cap('X',(340,422),ABTN,(.03030,-.00600)); cap('Y',(394,422),BBTN,(.01610,-.01100))
cap(None,(446,420),ABTN,(.00036,-.02942),50); cap('C',(491,470),ABTN,ABTN,36)
cap('X',(491,415),ABTN,(.00190,-.01730),40,LITTLE); cap('Y',(413,472),BBTN,(.01610,-.01240),40,LITTLE); cap('Z',(453,472),BBTN,(.03020,-.00740),40,LITTLE)
# the shoulder buttons: the same plastic, worn at the edge; the letter in the middle of the part that is on the back;
# LR of the front's texels per metre
LR=.686
def shoulder(name,middle,dx,w=40,h=38,S=6):
    hx,hy=w/2/N*L*1000/LR,h/2/N*L*1000/LR; x,z=np.meshgrid(((np.arange(w*S)+.5)/(w*S)*2-1)*hx,(1-(np.arange(h*S)+.5)/(h*S)*2)*hy); m=lines(name,x,z,.62,dx)
    noise=lambda a,b: np.asarray(Image.fromarray(rng.random((a,b)).astype(np.float32),'F').resize((w*S,h*S),Image.BICUBIC))-.5
    fine,dirt=noise(h,w),noise(6,7); out=x*np.sign(dx)*-1; worn=np.exp(-((out-3.4)/.9)**2)*(.34+.5*noise(7,3))+np.exp(-((abs(z)-6.4)/.5)**2)*.20*(out<4)
    rgb=tone*(1+.08*fine+.16*dirt+.9*np.clip(worn,0,1))[...,None]*(1-.26*m[...,None]); ro=np.clip(rub+.06*fine+.12*dirt+.12*worn,.2,1); ro+=(.62-ro)*m
    n=np.zeros((h*S,w*S,3)); n[...,2]=1; n[...,0]+=.04*fine; n=engrave(n,m,x[0,1]-x[0,0]); X,Y=int(middle[0]-w/2),int(middle[1]-h/2); s=np.s_[Y:Y+h,X:X+w]
    body[s]=np.concatenate([shrink(rgb,w,h),np.zeros((h,w,1))],-1); rough[s]=shrink(ro,w,h); norm[s]=shrink(n,w,h); norm[s]/=np.linalg.norm(norm[s],axis=2,keepdims=True)
shoulder('L',(333,471),-1.3); shoulder('R',(373,471),1.3)
b=body.copy(); b[...,3]/=2; out=lambda a,f:(np.clip(a,0,1)*255+.5).astype(np.uint8).tofile(HERE+'/'+f)
out(b*[1,1,1,255/255*256/255],'body.bin')
out(norm*.5+.5,'normal.bin'); out(rough,'rough.bin')
# the lens
gw,gh=512,1024; x0,x1=LENS['x']-LENS['w']/2,LENS['x']+LENS['w']/2; z1=L/2-LENS['top']; z0=z1-LENS['h']
SS=1; d=window(False,gw,gh,x0,x1,z0,z1); print('lens corners inside',[int(d['mat'][a,c_]) for a in (0,-1) for c_ in (0,-1)])
g=shrink(d['rgb'],gw,gh); bg=np.median(g.reshape(-1,3),0); print('lens colour',(bg*255).round(1))
g=(np.clip(g,0,1)*255+.5).astype(np.uint8); g[abs(g.astype(int)-np.round(bg*255)).max(2)<7]=np.round(bg*255)
f=g.reshape(-1,3); r=[]; i=0; ch=np.nonzero((f[1:]!=f[:-1]).any(1))[0]+1; st=np.concatenate([[0],ch]); en=np.concatenate([ch,[len(f)]])
o=bytearray()
for a,e in zip(st,en):
    n=e-a
    while n>0: k=min(n,255); o+=bytes((k,*f[a])); n-=k
open(HERE+'/lens.bin','wb').write(o); print('lens.bin',len(o))
# a look at it
def look(c): return np.clip(body[...,:3]+body[...,3:]*np.array(c)/255,0,1)
Image.fromarray((np.concatenate([look((0,205,210)),look((92,58,150)),norm*.5+.5,np.repeat(rough[...,None],3,2)],1)*255).astype(np.uint8)).save('/tmp/dg-bake.png'); Image.fromarray(g).resize((512,449)).save('/tmp/dg-lens.png')
