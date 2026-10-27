import csv,sys,statistics as st
rows=list(csv.DictReader(open(sys.argv[1],encoding='utf-8')))
z=[(int(r['ns_since_start']),int(r['exec_time_ns']),r['name']) for r in rows if r['thread']==rows[0]['thread']]
z.sort()
marks=[(s+d) for s,d,n in z if n=='pilote']
ends=[s+d for s,d,n in z]
t0=marks[len(marks)//4]
frames=[]
for a,b in zip(marks,marks[1:]):
    if a<t0: continue
    inside=[(s,d,n) for s,d,n in z if s>=a and s+d<=b+1]
    # union of all zones
    iv=sorted((s,s+d) for s,d,n in inside); u=0;cur=None
    for s,e in iv:
        if cur is None or s>cur[1]:
            if cur: u+=cur[1]-cur[0]
            cur=[s,e]
        else: cur[1]=max(cur[1],e)
    if cur: u+=cur[1]-cur[0]
    pil=sum(d for s,d,n in inside if n=='pilote')
    # zone self-time by name (not nested-aware): outermost per name
    byn={}
    for s,d,n in inside: byn[n]=byn.get(n,0)+d
    frames.append((b-a,u,pil,byn))
m=lambda i:st.median(f[i] for f in frames)/1e6
print('frames',len(frames),'wall ms',round(m(0),3),'in zones (union) ms',round(m(1),3),'outside zones ms',round(st.median(f[0]-f[1] for f in frames)/1e6,3),'pilote(present) ms',round(m(2),3))
for n in ('notre code','wgpu','pilote'):
    print(n,'sum ms (nested double-counted)',round(st.median(f[3].get(n,0) for f in frames)/1e6,3))
