"""Fausses alertes de S-3 : integration de A7, A8 et voisins (creation-astres.md § 6)."""
import numpy as np, math
from scipy.integrate import solve_ivp
MS=1.3271244e20;AU=1.495978707e11;YR=31557600.;ME=6.6743e-11*5.9722e24
mu0=MS*YR**2/AU**3
def rhs(gm):
    n=len(gm)
    def f(t,y):
        x=y[:3*n].reshape(n,3);d=x[None]-x[:,None];r2=(d*d).sum(2)+np.eye(n)
        w=gm[None]*r2**-1.5*(1-np.eye(n));a=(w[...,None]*d).sum(1)
        return np.concatenate([y[3*n:],a.ravel()])
    return f
def el(r,v,mu):
    R=np.linalg.norm(r);E=v@v/2-mu/R;h=np.cross(r,v);return -mu/2/E,np.linalg.norm(np.cross(v,h)/mu-r/R)
def circ(a,ph,mu,e=0): # starts at apoapsis-free: periapsis at phase
    q=a*(1-e);v=math.sqrt(mu*(1+e)/q);return np.array([q*math.cos(ph),q*math.sin(ph),0]),np.array([-v*math.sin(ph),v*math.cos(ph),0])
for m,a,e,aj,ej,mj in [(1,2.5,0,5.2039,.04785,317.8),(.1074,1.52376,.09337,5.2039,.04785,317.8),(1,7,0,5.2039,.04785,317.8),(.01,.85,0,.99913,.0159,1.0123)]:
    gm=np.array([1,m*3.0035e-6,mj*3.0035e-6])*mu0
    r1,v1=circ(a,1.,gm[0]+gm[1],e);r2,v2=circ(aj,0,gm[0]+gm[2],ej)
    y=np.concatenate([np.zeros(3),r1,r2,np.zeros(3),v1,v2]);T=1e4 if a>1 else 3000
    s=solve_ivp(rhs(gm),(0,T),y,method='DOP853',rtol=1e-9,atol=1e-11,t_eval=np.linspace(0,T,2001))
    A=[el(c[3:6]-c[:3],c[12:15]-c[9:12],gm[0]+gm[1]) for c in s.y.T];A=np.array(A)
    print(m,a,'a min/max',A[:,0].min(),A[:,0].max(),'e max',A[:,1].max(),flush=True)
