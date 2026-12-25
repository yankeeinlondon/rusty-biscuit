import sys,re,collections
txt=open(sys.argv[1]).read(); must=sys.argv[2]; top=int(sys.argv[3]); show=sys.argv[4] if len(sys.argv)>4 else '.'
samples=txt.split('=== SAMPLE\n')[1:]
incl=collections.Counter(); n=0; tot=0
IDLE=('futex','poll','epoll','nanosleep','syscall','recv','read','pthread_cond','wait')
for s in samples:
    for th in re.split(r'\nThread \d+ ',s):
        frames=re.findall(r'^#\d+\s+(?:0x[0-9a-f]+ in )?(.+?) \(',th,re.M)
        if not frames or any(f in frames[0] for f in IDLE): continue
        tot+=1
        if not re.search(must,'\n'.join(frames)): continue
        n+=1; seen=set()
        for f in frames:
            f=re.sub(r'::h[0-9a-f]{16}$','',f)
            for _ in range(4): f=re.sub(r'<[^<>]*>','<>',f)
            if f not in seen: seen.add(f); incl[f]+=1
print(f'matching on-cpu samples {n} (of {tot} on-cpu, {len(samples)} ticks)')
k=0
for f,c in incl.most_common():
    if not re.search(show,f): continue
    print(f'{100*c/n:5.1f}% {f[:140]}'); k+=1
    if k>=top: break
