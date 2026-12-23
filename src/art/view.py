"""Straight-on pictures of the model: colour (with baked shadow), normal in view space, depth, material."""
import os, sys
import numpy as np, dae
from PIL import Image
T=dae.X+"textures/"
def tex(name,size=2048,mode="RGB"):
    return np.asarray(Image.open(T+name).convert(mode).resize((size,size),Image.LANCZOS),float)/255
MATS=["Case","Plastic","Metal","Glass"]
def mats():
    out={}
    for m in MATS:
        a=tex(m+"_albedo.jpg"); ao=tex(m+"_AO.jpg",mode="L"); n=tex(m+"_normal.png")*2-1
        r=tex(m+"_roughness.jpg",mode="L"); e=tex(m+"_emissive.jpg") if m=="Glass" else None
        o=tex(m+"_opacity.jpg",mode="L") if m=="Glass" else None
        out[m]=dict(a=a,ao=ao,n=n,r=r,e=e,o=o)
    return out
def samp(t,uv):
    s=t.shape[0]; x=np.clip(uv[...,0]%1*s-.5,0,s-1.001); y=np.clip((1-uv[...,1]%1)*s-.5,0,s-1.001)
    i,j=x.astype(int),y.astype(int); fx,fy=x-i,y-j
    if t.ndim==3: fx,fy=fx[...,None],fy[...,None]
    return t[j,i]*(1-fx)*(1-fy)+t[j,i+1]*fx*(1-fy)+t[j+1,i]*(1-fx)*fy+t[j+1,i+1]*fx*fy
def draw(parts,axes,lo,hi,h,skip=()):
    """axes = (right, up, toward the viewer) as rows; lo/hi = window in (right, up). Returns dict of images, h px tall."""
    A=np.array(axes,float); s=h/(hi[1]-lo[1]); w=int(round((hi[0]-lo[0])*s))
    Z=np.full((h,w),-1e9); I=np.full((h,w),-1); B=np.zeros((h,w,3)); tri=[]
    k=0
    for name,g,m,p,n,uv in parts:
        if name in skip: continue
        q=p@A.T
        for t in range(len(q)):
            tri.append((m[1:],p[t],n[t],uv[t])); a=q[t]
            x=(a[:,0]-lo[0])*s-.5; y=(hi[1]-a[:,1])*s-.5
            d=(x[1]-x[0])*(y[2]-y[0])-(x[2]-x[0])*(y[1]-y[0])
            if d<-1e-9:   # faces the viewer (y runs down)
                x0,x1=max(int(np.ceil(x.min())),0),min(int(x.max()),w-1); y0,y1=max(int(np.ceil(y.min())),0),min(int(y.max()),h-1)
                if x0<=x1 and y0<=y1:
                    X,Y=np.meshgrid(np.arange(x0,x1+1),np.arange(y0,y1+1))
                    b1=((X-x[0])*(y[2]-y[0])-(x[2]-x[0])*(Y-y[0]))/d; b2=((x[1]-x[0])*(Y-y[0])-(X-x[0])*(y[1]-y[0]))/d; b0=1-b1-b2
                    z=b0*a[0,2]+b1*a[1,2]+b2*a[2,2]; sl=np.s_[y0:y1+1,x0:x1+1]
                    ok=(b0>=-1e-6)&(b1>=-1e-6)&(b2>=-1e-6)&(z>Z[sl])
                    Z[sl]=np.where(ok,z,Z[sl]); I[sl]=np.where(ok,k,I[sl]); B[sl]=np.where(ok[...,None],np.stack([b0,b1,b2],-1),B[sl])
            k+=1
    M=mats(); out=dict(rgb=np.zeros((h,w,3)),ao=np.ones((h,w)),n=np.zeros((h,w,3)),mat=np.full((h,w),-1),z=Z,rough=np.ones((h,w)),op=np.ones((h,w)))
    out["n"][...,2]=1
    ys,xs=np.nonzero(I>=0); ids=I[ys,xs]; b=B[ys,xs]
    mat=np.array([MATS.index(t[0]) for t in tri])[ids]
    P=np.array([t[1] for t in tri])[ids]; N=np.array([t[2] for t in tri])[ids]; U=np.array([t[3] for t in tri])[ids]
    uv=(U*b[...,None]).sum(1); nn=(N*b[...,None]).sum(1); nn/=np.linalg.norm(nn,axis=1,keepdims=True)
    e1,e2=P[:,1]-P[:,0],P[:,2]-P[:,0]; u1,u2=U[:,1]-U[:,0],U[:,2]-U[:,0]
    r=u1[:,0]*u2[:,1]-u2[:,0]*u1[:,1]; r=np.where(abs(r)<1e-12,1e-12,r)[:,None]
    tg=(e1*u2[:,1:2]-e2*u1[:,1:2])/r; bt=(e2*u1[:,0:1]-e1*u2[:,0:1])/r
    tg-=nn*(tg*nn).sum(1,keepdims=True); tg/=np.linalg.norm(tg,axis=1,keepdims=True)+1e-12
    bs=np.sign((np.cross(nn,tg)*bt).sum(1,keepdims=True)); bt=np.cross(nn,tg)*bs
    for i,m in enumerate(MATS):
        s_=mat==i
        if not s_.any(): continue
        y,x=ys[s_],xs[s_]; u=uv[s_]; t=M[m]
        out["rgb"][y,x]=samp(t["a"],u); out["ao"][y,x]=samp(t["ao"],u); out["rough"][y,x]=samp(t["r"],u); out["mat"][y,x]=i
        if t["o"] is not None: out["op"][y,x]=samp(t["o"],u)
        c=samp(t["n"],u); v=tg[s_]*c[:,:1]+bt[s_]*c[:,1:2]+nn[s_]*c[:,2:3]; v/=np.linalg.norm(v,axis=1,keepdims=True)
        out["n"][y,x]=v@A.T
    return out
def save(a,f): Image.fromarray((np.clip(a,0,1)*255+.5).astype(np.uint8)).save(f)
if __name__=="__main__":
    _,parts=dae.load(); H=1100
    F=((1,0,0),(0,1,0),(0,0,1)); K=((-1,0,0),(0,1,0),(0,0,-1)); S=((0,0,-1),(0,1,0),(1,0,0)); TOP=((1,0,0),(0,0,-1),(0,1,0))
    f=draw(parts,F,(-72,-116),(72,116),H); k=draw(parts,K,(-72,-116),(72,116),H); s=draw(parts,S,(-32,-116),(32,116),H)
    row=lambda d: np.concatenate([d["rgb"],np.repeat(d["ao"][...,None],3,2)],1)
    save(np.concatenate([f["rgb"],k["rgb"],s["rgb"],f["n"]*.5+.5],1),"/tmp/dg-view.png")
    t=draw(parts,TOP,(-72,-32),(72,32),400); save(np.concatenate([t["rgb"],t["n"]*.5+.5],1),"/tmp/dg-top.png")
