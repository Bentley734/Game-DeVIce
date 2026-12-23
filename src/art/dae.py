"""Reads the COLLADA model: triangles per material with positions, normals and texture spots, in world space."""
import os, sys, xml.etree.ElementTree as E, numpy as np
X=os.path.join(sys.argv[1] if len(sys.argv)>1 else os.path.expanduser("~/gbc-model/x/model/model"),"")   # the folder with model.dae and textures/
def load(path=X+"model.dae"):
    r=E.parse(path).getroot(); ns={"c":r.tag[1:].split("}")[0]}; q=lambda n,p:n.findall(p,ns)
    up=r.find(".//c:up_axis",ns); unit=r.find(".//c:unit",ns); info=(up.text if up is not None else None, unit.attrib if unit is not None else None)
    geo={}
    for g in q(r,".//c:geometry"):
        m=g.find("c:mesh",ns); src={}
        for s in q(m,"c:source"):
            f=s.find("c:float_array",ns); a=s.find(".//c:accessor",ns)
            src["#"+s.get("id")]=np.array(f.text.split(),float).reshape(-1,int(a.get("stride","1")))
        vert={ "#"+v.get("id"): v.find("c:input[@semantic=\"POSITION\"]",ns).get("source") for v in q(m,"c:vertices")}
        parts=[]
        for t in q(m,"c:triangles")+q(m,"c:polylist")+q(m,"c:polygons"):
            inp=[(i.get("semantic"),i.get("source"),int(i.get("offset")),i.get("set")) for i in q(t,"c:input")]
            w=max(i[2] for i in inp)+1; p=np.array(" ".join(x.text for x in q(t,"c:p")).split(),int).reshape(-1,w)
            if t.tag.endswith("polylist"):
                vc=np.array(t.find("c:vcount",ns).text.split(),int); o=np.concatenate([[0],np.cumsum(vc)]); idx=[]
                for a,n in zip(o,vc):
                    for k in range(1,n-1): idx+=[a,a+k,a+k+1]
                p=p[idx]
            d={}
            for sem,s,off,st in inp:
                a=src[vert[s]] if sem=="VERTEX" else src[s]
                d.setdefault({"VERTEX":"p","NORMAL":"n","TEXCOORD":"uv"}.get(sem,sem),a[p[:,off]].reshape(-1,3,a.shape[1]))
            parts.append((t.get("material"),d))
        geo["#"+g.get("id")]=(g.get("name"),parts)
    out=[]
    def walk(n,M):
        for t in n:
            k=t.tag.split("}")[1]
            if k=="matrix": M=M@np.array(t.text.split(),float).reshape(4,4)
            elif k=="translate": T=np.eye(4); T[:3,3]=np.array(t.text.split(),float); M=M@T
            elif k=="scale": M=M@np.diag(list(map(float,t.text.split()))+[1])
            elif k=="rotate":
                x,y,z,a=map(float,t.text.split()); a=np.radians(a); u=np.array([x,y,z]); K=np.array([[0,-z,y],[z,0,-x],[-y,x,0]]); R=np.eye(4); R[:3,:3]=np.eye(3)+np.sin(a)*K+(1-np.cos(a))*K@K; M=M@R
        for t in q(n,"c:instance_geometry"):
            name,parts=geo[t.get("url")]; mats={i.get("symbol"):i.get("target") for i in q(t,".//c:instance_material")}
            for mat,d in parts:
                p=d["p"]@M[:3,:3].T+M[:3,3]; nn=d["n"]@np.linalg.inv(M[:3,:3]); nn/=np.linalg.norm(nn,axis=2,keepdims=True)+1e-12
                out.append((n.get("name"),name,mats.get(mat,mat),p,nn,d["uv"][:,:,:2]))
        for t in q(n,"c:node"): walk(t,M)
    for v in q(r,".//c:visual_scene"):
        for n in q(v,"c:node"): walk(n,np.eye(4))
    return info,out
if __name__=="__main__":
    info,o=load(); print(info)
    lo=np.min([x[3].reshape(-1,3).min(0) for x in o],0); hi=np.max([x[3].reshape(-1,3).max(0) for x in o],0); print("all",lo.round(4),hi.round(4),(hi-lo).round(4))
    for n,g,m,p,nn,uv in o: print(n,"|",g,"|",m,len(p),"lo",p.reshape(-1,3).min(0).round(3),"hi",p.reshape(-1,3).max(0).round(3),"uv",uv.reshape(-1,2).min(0).round(2),uv.reshape(-1,2).max(0).round(2))
