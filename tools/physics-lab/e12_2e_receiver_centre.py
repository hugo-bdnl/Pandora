"""Lot 2e d'E1.2 : erreur de position d'une ombre quand le temps de lumière est pris au CENTRE du récepteur.

Source : vecteurs JPL Horizons barycentriques (km, km/s, TDB), téléchargés puis gardés en cache dans le dossier temporaire.
Récepteur sphérique ; compare l'ombre avec tau au centre et avec tau au point d'ombre (itéré), sur les instants de transit.
Résultats : docs/physics/ombres-eclipses.md § 2, « Rendu ». Usage : python -I tools/physics-lab/e12_2e_receiver_centre.py
"""
import urllib.request,urllib.parse,math,hashlib,os,tempfile
CACHE=os.path.join(tempfile.gettempdir(),'pandora-e12-2e');os.makedirs(CACHE,exist_ok=True)
C=299792.458;RS=695700.
def get(b,a,z,step):
    q=dict(format='text',COMMAND=f"'{b}'",EPHEM_TYPE='VECTORS',CENTER="'500@0'",START_TIME=f"'{a}'",STOP_TIME=f"'{z}'",STEP_SIZE=f"'{step}'",REF_PLANE='FRAME',OUT_UNITS="'KM-S'",VEC_TABLE='2',CSV_FORMAT='YES',OBJ_DATA='NO',TIME_TYPE='TDB')
    u='https://ssd.jpl.nasa.gov/api/horizons.api?'+urllib.parse.urlencode(q)
    f=os.path.join(CACHE,hashlib.md5(u.encode()).hexdigest())
    if not os.path.exists(f): open(f,'wb').write(urllib.request.urlopen(u,timeout=100).read())
    t=open(f).read()
    if '$$SOE' not in t: raise SystemExit(t[:600])
    o=[]
    for l in t.split('$$SOE')[1].split('$$EOE')[0].strip().splitlines():
        p=l.split(',');v=list(map(float,p[2:8]));o.append((p[1].strip(),v[:3],v[3:]))
    return o
sub=lambda a,b:[x-y for x,y in zip(a,b)]
dot=lambda a,b:sum(x*y for x,y in zip(a,b))
nrm=lambda a:math.sqrt(dot(a,a))
def ret(x,r,v):
    tau=nrm(sub(x,r))/C
    for _ in range(4): tau=nrm(sub(x,[p-q*tau for p,q in zip(r,v)]))/C
    return [p-q*tau for p,q in zip(r,v)],tau
def hit(s,o,c,R):
    d=sub(o,s);n=nrm(d);d=[k/n for k in d];w=sub(o,c);b=dot(w,d);disc=b*b-dot(w,w)+R*R
    if disc<0:return None
    h=-b-math.sqrt(disc)
    if h<=0:return None
    return [p+h*k for p,k in zip(o,d)]
def run(name,pl,moon,R,a,z,step):
    P=get(pl,a,z,step);M=get(moon,a,z,step);S=get('10',a,z,step)
    best=None;n=0;mxg=0;mng=1e9;mxs=0
    for (t,rp,vp),(_,rm,vm),(_,rs,vs) in zip(P,M,S):
        g=hit(rs,rm,rp,R)
        sc,tc=ret(rp,rs,vs);oc,toc=ret(rp,rm,vm);xc=hit(sc,oc,rp,R)
        if xc is None:continue
        x=xc
        for _ in range(8):
            s,_=ret(x,rs,vs);o,to=ret(x,rm,vm);x2=hit(s,o,rp,R)
            if x2 is None:break
            x=x2
        if x2 is None:continue
        n+=1
        e=nrm(sub(x,xc));d=sub(x,s);dd=nrm(d);sh=sub(oc,o)
        perp=math.sqrt(max(0,dot(sh,sh)-(dot(sh,d)/dd)**2))
        cosi=-dot(sub(x,rp),d)/dd/R
        full=nrm(sub(x,g)) if g else float('nan')
        if g:mxg=max(mxg,full if cosi>.3 else 0);mng=min(mng,full)
        pen=2*RS/nrm(sub(o,s))*nrm(sub(x,o))
        row=(e,t,perp,cosi,full,toc-to,nrm(vm),pen,nrm(vp),nrm(sub(vm,vp)))
        mxs=max(mxs,perp)
        if best is None or e>best[0]:best=row
    if not best:print(name,'aucun transit');return
    e,t,perp,cosi,full,dt,v,pen,vp,vr=best
    print(f"{name:10s} n={n:4d} errmax_sol={e:.4f}km err_perp_max={mxs:.4f} e/R={e/R:.1e} px={e/(2*R)*1000:.5f} pen={pen:.0f}km e/pen={e/pen:.1e} | cos_i={cosi:.2f} dtau={dt:.4f}s |v_lune|={v:.2f} vP={vp:.2f} vrel={vr:.2f} retard total {mng:.2f}..{mxg:.2f}km  {t[5:22]}")
J=('2026-01-01','2026-03-01','5 m')
for n,b in(('Io','501'),('Europe','502'),('Ganymede','503'),('Callisto','504')): run(n,'599',b,71492.,*J)
run('Callisto37','599','504',71492.,'2037-05-26','2037-06-14','5 m')
run('Lune','399','301',6378.137,'2026-08-12 16:30','2026-08-12 19:00','1 m')
run('Lune2035','399','301',6378.137,'2035-09-02 00:00','2035-09-02 04:00','1 m')
run('Charon>Pl','999','901',1188.3,'1988-01-06 22:00','1988-01-07 05:00','1 m')
run('Pl>Charon','901','999',606.,'1988-01-01','1988-01-14','1 m')
for n,b in(('Mimas','601'),('Encelade','602'),('Tethys','603'),('Dione','604'),('Rhea','605')): run(n,'699',b,60268.,'2025-05-01','2025-05-31','5 m')
run('Titan','699','606',60268.,'2025-04-01','2025-08-01','10 m')
run('Triton?','899','801',24764.,'2026-01-01','2026-01-20','5 m')
run('Jup>Io','501','599',1821.5,'2026-01-01','2026-01-10','5 m')
for n,b in(('Soleil','10'),('Terre','399'),('Jupiter','599'),('Saturne','699'),('Pluton','999'),('Mercure','199')):
    r=get(b,'2026-01-31','2026-01-31 01:00','60 m')[0];v=nrm(r[2]);
    if n=='Soleil':S=r;print('Soleil v',v*1000,'m/s v/c',v/C);continue
    x=r[1];s,tau=ret(x,S[1],S[2]);a=sub(S[1],x);b2=sub(s,x)
    cr=[a[1]*b2[2]-a[2]*b2[1],a[2]*b2[0]-a[0]*b2[2],a[0]*b2[1]-a[1]*b2[0]];ang=nrm(cr)/nrm(a)/nrm(b2)
    u=[k/nrm(b2) for k in b2];vp=math.sqrt(v*v-dot(r[2],u)**2)
    print(n,'angle retard/geometrique',ang,' v_perp/c',vp/C,' rayon Soleil rad',RS/nrm(a), 'd',nrm(a))
