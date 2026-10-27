import csv,statistics as st,sys,subprocess,os,json
exe=os.path.abspath('target/release/pandora-lab.exe')
def run(name,scn,present='immediate',env=None,dur=30):
    e=dict(os.environ); e.update(env or {})
    out=f'sw/{name}'
    r=subprocess.run([exe,'--scenario',scn,'--warmup-s','5','--duration-s',str(dur),'--present',present,'--out',out],env=e,capture_output=True,text=True)
    if r.returncode: print(name,'ERR',r.stderr[-300:]); return
    rows=[x for x in csv.DictReader(open(out+'/frames.csv')) if float(x['t_wall_s'])>5]
    t=[float(x['t_wall_s']) for x in rows]; dt=[b-a for a,b in zip(t,t[1:])]
    g=lambda k:[float(x[k]) for x in rows]
    rj=json.load(open(out+'/run.json'))
    print(f"{name:28s} obtained={rj['presentModeObtained']:9s} res={rj['resolution']} fps_mean={(len(t)-1)/(t[-1]-t[0]):6.1f} fps_med={1/st.median(dt):6.1f} frame_ms={st.mean(g('cpu_frame_ms')):.3f} wait_mean={st.mean(g('cpu_wait_ms')):.3f} wait_med={st.median(g('cpu_wait_ms')):.3f} active_mean={st.mean(g('cpu_active_ms')):.3f} submit_med={st.median(g('cpu_submit_ms')):.3f}",flush=True)
if __name__=='__main__':
    for scn in ('drawcalls','path'):
        pre='dc' if scn=='drawcalls' else 'path'
        run(f'{pre}-win-imm-lat2',scn)
        if scn=='drawcalls':
            for l in (1,3,4): run(f'{pre}-win-imm-lat{l}',scn,env={'PANDORA_LAT':str(l)})
        run(f'{pre}-win-mailbox',scn,'mailbox')
        run(f'{pre}-win-fifo',scn,'fifo')
        run(f'{pre}-borderless-imm',scn,env={'PANDORA_FS':'borderless'})
        run(f'{pre}-borderless-mailbox',scn,'mailbox',env={'PANDORA_FS':'borderless'})
        run(f'{pre}-exclusive-imm',scn,env={'PANDORA_FS':'exclusive'})
        run(f'{pre}-exclusive-fifo',scn,'fifo',env={'PANDORA_FS':'exclusive'})
