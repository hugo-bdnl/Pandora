import csv,sys,statistics as st
for n in sys.argv[1:]:
    rows=list(csv.DictReader(open(f'tr/{n}.csv',encoding='utf-8')))
    th=rows[0]['thread']
    a=[(int(r['ns_since_start']),int(r['exec_time_ns'])) for r in rows if r['name']=='diag acquire' and r['thread']==th]
    p=[int(r['exec_time_ns']) for r in rows if r['name']=='pilote' and r['thread']==th]
    a=a[len(a)//4:]; d=sorted(x[1]/1e6 for x in a); p=p[len(p)//4:]
    wall=(a[-1][0]-a[0][0])/1e6/(len(a)-1)
    q=lambda f:d[int(f*(len(d)-1))]
    print(f"{n:8s} frames={len(d)} wall/frame={wall:.3f}ms acquire: mean={st.mean(d):.3f} med={q(.5):.3f} p90={q(.9):.3f} p99={q(.99):.3f} max={d[-1]:.1f} >1ms={100*sum(x>1 for x in d)/len(d):.0f}%  present mean={st.mean(p)/1e6:.3f} max={max(p)/1e6:.2f}")
