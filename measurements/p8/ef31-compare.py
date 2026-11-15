import json,sys
sp=sys.argv[1]
def load(n): return json.load(open(f"{sp}/{n}.json"))
def view(r):
    j=[ (e['epoch_tdb_s'],e['kind'],e['origin'],e['status'], e['seq'] if e['origin']=='user' else None) for e in r['journal']]
    return j
print("keys:", sorted(load('ca23_events_t6').keys()))
for grp,ref,others in [("CA-23","ca23_events_t6",["ca23_events_t1","ca23_run_t6","ca23_run_t1","ca23_run_t2","ca23_run_t12"]),
                       ("demo","demo_events_t6",["demo_events_file_script","demo_run_t6","demo_run_t1","demo_run_t2","demo_run_t12"])]:
    a=load(ref)
    print(grp,ref,a['state_hash'],a['counters'])
    for o in others:
        b=load(o)
        print("  ",o,b['state_hash'],"hash_eq",a['state_hash']==b['state_hash'],"counters_eq",a['counters']==b['counters'],"journal_eq",view(a)==view(b), "warnings",b.get('warnings'))
