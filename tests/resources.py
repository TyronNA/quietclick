"""Profile a disposable MCP child. No clicks or saved screenshots."""
import json, statistics, subprocess, time, sys
from pathlib import Path

binary = Path(__file__).resolve().parents[1]/'target/release/quietclick'
p = subprocess.Popen([binary],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def stats(label):
    rss,cpu = subprocess.check_output(['ps','-p',str(p.pid),'-o','rss=,%cpu='],text=True).split()
    print(label,'RSS MiB',round(int(rss)/1024,2),'CPU%',cpu,flush=True)
def run(name,n,**args):
    req=json.dumps(dict(jsonrpc='2.0',id=1,method='tools/call',params=dict(name=name,arguments=args)))
    times=[]
    for i in range(n):
        start=time.perf_counter()
        print(req,file=p.stdin,flush=True)
        r=json.loads(p.stdout.readline())['result']
        times.append((time.perf_counter()-start)*1000)
        if r.get('isError'):
            print(name,'skipped',r['content'][0]['text'][:100]);return False
        if n>=50 and (i+1)%(n//5)==0: stats(f'{name} {i+1}')
    if n>1: print(name,'median/p95 ms',round(statistics.median(times),2),round(sorted(times)[int(.95*n)],2),flush=True)
    return True
try:
    run('stop_frame',1)
    stats('start')
    run('apps',250)
    run('observe',50,app='Finder',menus=True,max=10)
    if len(sys.argv)>1 and run('frame',100,app=sys.argv[1]):
        stats('stream')
        time.sleep(12)
        stats('auto-stop')
        run('frame',10,app=sys.argv[1])
    run('stop_frame',1)
    time.sleep(3)
    stats('idle')
    out=subprocess.run(['leaks','-quiet',str(p.pid)],capture_output=True,text=True)
    print('leaks exit',out.returncode)
    print('\n'.join(l for l in out.stdout.splitlines() if 'leak' in l or 'footprint' in l)[:500],out.stderr[:200])
finally:
    p.stdin.close()
    p.wait(timeout=10)
