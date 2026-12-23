"""Etoile de 1 Msun posee a l interieur de l orbite de la Terre, 4 distances x 8 phases (creation-astres.md § 6, E1 et E2)."""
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
print('Etoile 1 Msun circulaire autour du Soleil a a_b, Terre garde son etat')
for ab in (0.05,0.2,0.35,0.8):
  for ph in np.arange(8)*math.pi/4:
    gm=np.array([1,1,3.0035e-6])*mu0
    re,ve=circ(1,0,mu0);rs,vs=circ(ab,ph,2*mu0)
    rb,vb=rs/2,vs/2; a,e=el(re-rb,ve-vb,2*mu0)
    y=np.concatenate([np.zeros(3),rs,re,np.zeros(3),vs,ve])
    hit=lambda t,y:min(np.linalg.norm(y[6:9]-y[0:3]),np.linalg.norm(y[6:9]-y[3:6]))-.0047
    hit.terminal=True
    esc=lambda t,y:np.linalg.norm(y[6:9]-(y[0:3]+y[3:6])/2)-100
    esc.terminal=True
    s=solve_ivp(rhs(gm),(0,300),y,method='DOP853',rtol=1e-9,atol=1e-11,events=[hit,esc],max_step=5)
    y=s.y[:,-1]; a2,e2=el(y[6:9]-(y[0:3]+y[3:6])/2,y[15:18]-(y[9:12]+y[12:15])/2,2*mu0)
    print(f'ab={ab} ph={math.degrees(ph):.0f} : a={a:.3f} e={e:.3f} q={a*(1-e):.3f} lim={2.3875*ab:.3f} | fin t={s.t[-1]:.1f} an ',['contact' if len(s.t_events[0]) else 'ejectee' if len(s.t_events[1]) else 'liee'][0],f'a={a2:.3f} e={e2:.3f}')
