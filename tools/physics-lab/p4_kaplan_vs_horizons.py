"""P4 review (2026-11-03): Kaplan 2005 (USNO Circ. 179 eq. 2.6) TDB-TT + leap table vs Horizons TDB-UT, 1976-2076.

Usage: python -I tools/physics-lab/p4_kaplan_vs_horizons.py  (network: ssd.jpl.nasa.gov)
Samples at 12:00 UTC (never on a leap boundary) with a fixed step; prints the worst |code - Horizons|.
"""
import math, datetime as dt, urllib.request, urllib.parse, sys

LEAPS = [(1972,1,1,10),(1972,7,1,11),(1973,1,1,12),(1974,1,1,13),(1975,1,1,14),(1976,1,1,15),(1977,1,1,16),
 (1978,1,1,17),(1979,1,1,18),(1980,1,1,19),(1981,7,1,20),(1982,7,1,21),(1983,7,1,22),(1985,7,1,23),(1988,1,1,24),
 (1990,1,1,25),(1991,1,1,26),(1992,7,1,27),(1993,7,1,28),(1994,7,1,29),(1996,1,1,30),(1997,7,1,31),(1999,1,1,32),
 (2006,1,1,33),(2009,1,1,34),(2012,7,1,35),(2015,7,1,36),(2017,1,1,37)]
J2000 = dt.datetime(2000,1,1,12)

def dat(d):
    v=None
    for y,m,dd,x in LEAPS:
        if d>=dt.datetime(y,m,dd): v=x
    return v

def kaplan(t):
    return (0.001657*math.sin(628.3076*t+6.2401)+0.000022*math.sin(575.3385*t+4.2970)
      +0.000014*math.sin(1256.6152*t+6.1969)+0.000005*math.sin(606.9777*t+4.0212)
      +0.000005*math.sin(52.9691*t+0.4444)+0.000002*math.sin(21.3299*t+5.5431)
      +0.000010*t*math.sin(628.3076*t+4.2490))

def code_tdb_minus_ut(d):
    lab=(d-J2000).total_seconds(); tt=lab+dat(d)+32.184
    return dat(d)+32.184+kaplan(tt/(86400*36525))

def horizons(start, stop, step):
    p={"format":"text","COMMAND":"'499'","CENTER":"'500@399'","EPHEM_TYPE":"'OBSERVER'","QUANTITIES":"'30'",
       "TIME_TYPE":"'UT'","TIME_DIGITS":"'FRACSEC'","START_TIME":f"'{start}'","STOP_TIME":f"'{stop}'","STEP_SIZE":f"'{step}'"}
    t=urllib.request.urlopen("https://ssd.jpl.nasa.gov/api/horizons.api?"+urllib.parse.urlencode(p),timeout=120).read().decode()
    rows=t[t.find("$$SOE")+5:t.find("$$EOE")].strip().splitlines()
    out=[]
    for r in rows:
        f=r.split(); out.append((dt.datetime.strptime(f[0]+" "+f[1],"%Y-%b-%d %H:%M:%S.%f"),float(f[2])))
    return out

if __name__=="__main__":
    worst=(0,None); by_decade={}
    for a,b in [("1976-01-01 12:00","2026-01-01 12:00"),("2026-01-11 12:00","2076-12-30 12:00")]:
        for d,v in horizons(a,b,"10 d"):
            e=code_tdb_minus_ut(d)-v
            by_decade.setdefault(d.year//10*10,[]).append(abs(e))
            if abs(e)>abs(worst[0]): worst=(e,d)
    for k in sorted(by_decade): print(k, "n=%d max=%.2f us"%(len(by_decade[k]),1e6*max(by_decade[k])))
    print("worst %.2f us at %s"%(1e6*worst[0],worst[1]))
