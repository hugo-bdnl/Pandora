import csv, sys, statistics
def pct(v,p):
    v=sorted(v); return v[min(len(v)-1,int(round((len(v)-1)*p)))]
for d in sys.argv[1:]:
    rows=list(csv.DictReader(open(d+'/frames.csv')))
    n=len(rows)
    # frame time from successive t_wall_s
    t=[float(r['t_wall_s']) for r in rows]
    dt=[(t[i+1]-t[i])*1000 for i in range(n-1)]
    cols=['gpu_total_ms','gpu_stars_ms','gpu_planets_ms','gpu_tonemap_ms','gpu_atmosphere_ms','cpu_frame_ms','cpu_active_ms']
    print(d, 'frames',n,'duree %.1f s'%(t[-1]-t[0]))
    print('  frame interval: median %.3f ms (%.1f fps), p99 %.3f, max %.3f'%(statistics.median(dt),1000/statistics.median(dt),pct(dt,.99),max(dt)))
    print('  fps moyen %.1f'%((n-1)/(t[-1]-t[0])))
    for c in cols:
        v=[float(r[c]) for r in rows]
        print('  %s: median %.4f p99 %.4f max %.4f'%(c,statistics.median(v),pct(v,.99),max(v)))
    alt=[float(r['cam_altitude_m']) for r in rows]
    print('  altitude min %.4g max %.4g ; clamped %d'%(min(alt),max(alt),sum(int(r['sim_clamped']) for r in rows)))
