#!/usr/bin/env python3
"""rt.py [-n N] [-e K=V]... -- cmd...: wall/user/sys/maxrss of a command."""
import os,sys,time,subprocess,resource
a=sys.argv[1:]; n=1; env=dict(os.environ)
while a and a[0]!='--':
    if a[0]=='-n': n=int(a[1]); a=a[2:]
    elif a[0]=='-e': k,v=a[1].split('=',1); env[k]=v; a=a[2:]
    else: break
cmd=a[1:] if a and a[0]=='--' else a
for _ in range(n):
    r0=resource.getrusage(resource.RUSAGE_CHILDREN); t0=time.monotonic()
    p=subprocess.run(cmd,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,env=env)
    t1=time.monotonic(); r1=resource.getrusage(resource.RUSAGE_CHILDREN)
    print(f"{t1-t0:6.2f}s wall {r1.ru_utime-r0.ru_utime:6.2f} user {r1.ru_stime-r0.ru_stime:5.2f} sys rc={p.returncode}  {' '.join(cmd[-1:])}",flush=True)
