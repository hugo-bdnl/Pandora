"""Rayon d une planete creee (creation-astres.md § 2.1), reference independante du code ; revue du lot 1b-1 d E2.1."""
import math
Cc=[17.,28.,46.,77.,129.,215.,318.,464.,774.,1292.,2154.,3594.]
T=[(0,[1.014,.993,.983,1.011,1.05,1.074,1.081,1.084,1.091,1.096,1.075,1.03]),(10,[.576,.738,.845,.931,.997,1.041,1.058,1.068,1.082,1.09,1.072,1.028]),(25,[0,.4,.666,.82,.924,.993,1.026,1.046,1.069,1.082,1.067,1.025]),(50,[0,0,0,.633,.81,.92,.974,1.011,1.048,1.068,1.058,1.02]),(100,[0,0,0,0,.578,.782,.878,.942,1.007,1.041,1.041,1.01])]
RJ=7.1492e7/6.371e6
def rc(m,x):
    l=math.log10(min(max(m,.01),316));q8=(.0592*2/3+.0975)*l*l+(.2337*2/3+.4938)*l+(.3102*2/3+.7932)
    q7=lambda x:(.0912*x+.1603)*l*l+(.333*x+.7387)*l+.4639*x+1.1193
    r=q8*q7(x)/q7(0);return r*(m/.01)**(1/3) if m<.01 else r
def col(j,x,g,bare):
    core=(1-g)*Cc[j];nd=[(n,r[j]*RJ) for n,r in T if r[j]>0]+[(Cc[j],bare)]
    for (a,ra),(b,rb) in zip(nd,nd[1:]):
        if core<=b:return ra+(rb-ra)*(core-a)/(b-a)
    return bare
def G(m,x,g,mode):
    j=max([k for k in range(12) if Cc[k]<=m] or [0]); 
    if j==11:return col(11,x,g,rc(m if mode=='B' else Cc[11],x))
    w=math.log(m/Cc[j])/math.log(Cc[j+1]/Cc[j])
    b=(lambda k:rc(m,x)) if mode=='B' else (lambda k:rc(Cc[k],x))
    r=(1-w)*col(j,x,g,b(j))+w*col(j+1,x,g,b(j+1))
    if mode=='C': r+=(1-g)*(rc(m,x)-(1-w)*rc(Cc[j],x)-w*rc(Cc[j+1],x))
    return r
def N(m,x,g):return rc((1-g)*m,x)+2.06*m**-.21*(g/.05)**.59
def R(m,xi,g,mode='A'):
    x=min(xi/(1-g),1) if g<1 else 0
    if g<=0:return rc(m,x)
    if m<=17:return N(m,x,g)
    if m>=20:return G(m,x,g,mode)
    w=math.log(m/17)/math.log(20/17);return (1-w)*N(m,x,g)+w*G(m,x,g,mode)
def N(m,x,g):
    return rc((1-g)*m,x)+2.06*(g/.05)**.59*(m**-.21 if m>=1 else m**(1/3))
def R(m,xi,g):
    x=min(xi/(1-g),1) if g<1 else 0
    if g<=0:return rc(m,x)
    if m<=17:return N(m,x,g)
    if m>=20:return G(m,x,g,'C')
    w=math.log(m/17)/math.log(20/17);return (1-w)*N(m,x,g)+w*G(m,x,g,'C')
for c in [(1,0,0),(1,.5,0),(1,1,0),(.1,0,0),(.001,0,0),(5,.25,0),(5,0,.05),(10,.3,.1),(18.5,.3,.1),(30,.2,.3),(95.16,.13,.737),(317.83,.04,.92),(.1,0,.05),(77,0,.5),(5000,.1,.5),(50,0,1.),(22,.0,1e-24),(22,0,0)]: print(c,repr(R(*c)))
print(R(1-1e-14,0,.1)/R(1+1e-14,0,.1)-1, R(1/5.9722e24,0,.1)*6.371e6)
