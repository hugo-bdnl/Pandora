import csv,json,sys,statistics as st
def stats(d):
    r=json.load(open(d+'/run.json',encoding='utf-8'))
    w=r.get('warmupS',10)
    rows=list(csv.DictReader(open(d+'/frames.csv',encoding='utf-8')))
    rows=[x for x in rows if float(x['t_wall_s'])>=w]
    t=[float(x['t_wall_s']) for x in rows]
    n=len(rows)
    fps_mean=(n-1)/(t[-1]-t[0])
    dt=[(b-a) for a,b in zip(t,t[1:])]
    fps_med=1/st.median(dt)
    col=lambda c:[float(x[c]) for x in rows]
    q=lambda v,f:sorted(v)[int(f*(len(v)-1))]
    return dict(n=n,fps_mean=fps_mean,fps_med=fps_med,act=st.mean(col('cpu_active_ms')),wait=st.mean(col('cpu_wait_ms')),sub_med=st.median(col('cpu_submit_ms')),sub_p99=q(col('cpu_submit_ms'),.99),gpu=st.median(col('gpu_total_ms')),frame=st.mean(col('cpu_frame_ms')),pl=st.median(col('gpu_planets_ms')) if 'gpu_planets_ms' in rows[0] else 0)
for d in sys.argv[1:]:
    s=stats(d)
    print(d.split('/')[-1].ljust(14),' '.join(f"{k}={v:.3f}" if isinstance(v,float) else f"{k}={v}" for k,v in s.items()))
