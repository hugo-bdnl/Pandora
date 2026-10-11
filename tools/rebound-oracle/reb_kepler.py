"""REBOUND oracle for the Kepler checks (same ICs as kepler-pandora.ts). Local only (REBOUND is GPL, ENF-15).
Usage: python reb_kepler.py <e> <M0 rad> <periods> <SI|G1> [raan,inc,argp rad]"""
import sys, math, rebound
GM=1.32712440041279419e20; AU=149_597_870_700.0
e=float(sys.argv[1]); m0=float(sys.argv[2]); nP=float(sys.argv[3]); units=sys.argv[4]
ang=[float(x) for x in (sys.argv[5] if len(sys.argv)>5 else "0.7,0.3,0.4").split(",")]
def rot(O,i,w):
    cO,sO,ci,si,cw,sw=math.cos(O),math.sin(O),math.cos(i),math.sin(i),math.cos(w),math.sin(w)
    return [cO*cw-sO*sw*ci,-cO*sw-sO*cw*ci,sO*si, sO*cw+cO*sw*ci,-sO*sw+cO*cw*ci,-cO*si, sw*si,cw*si,ci]
R=rot(*ang)
def kep(mu,a,e,M):
    E=M if e<0.8 else math.pi
    for _ in range(100):
        d=(E-e*math.sin(E)-M)/(1-e*math.cos(E)); E-=d
        if abs(d)<1e-15: break
    b=a*math.sqrt(1-e*e); n=math.sqrt(mu/a**3); ed=n/(1-e*math.cos(E))
    p=[a*(math.cos(E)-e), b*math.sin(E),0]; v=[-a*math.sin(E)*ed, b*math.cos(E)*ed,0]
    f=lambda x:[R[0]*x[0]+R[1]*x[1]+R[2]*x[2],R[3]*x[0]+R[4]*x[1]+R[5]*x[2],R[6]*x[0]+R[7]*x[1]+R[8]*x[2]]
    return f(p),f(v)
if units=="SI": G=1.0; mS=GM; mP=1.0; a=AU
else: G=1.0; mS=1.0; mP=1.0/GM; a=1.0
mu=mS+mP; P=2*math.pi*math.sqrt(a**3/mu)
def ref(t):
    ph=t/P; ph-=math.floor(ph); return kep(mu,a,e,m0+2*math.pi*ph)
p,v=ref(0.0)
sim=rebound.Simulation(); sim.G=G; sim.integrator="ias15"; sim.exact_finish_time=0
sim.add(m=mS); sim.add(m=mP,x=p[0],y=p[1],z=p[2],vx=v[0],vy=v[1],vz=v[2])
if units=="SI": sim.dt=0.01*86400
out=[]
for m in ([10.37,nP] if nP>20 else [nP]):
    sim.integrate(m*P)
    s,q=sim.particles[0],sim.particles[1]
    rr=ref(sim.t)[0]
    out.append(f"{m}P: {math.dist([q.x-s.x,q.y-s.y,q.z-s.z],rr)/a:.2e}")
print(units, sys.argv[1:4], out, "steps?", sim.steps_done if hasattr(sim,'steps_done') else '')
