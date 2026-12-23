import gdb, os, threading, time, signal
OUT=open(os.environ['PMP_OUT'],'w')
INTERVAL=float(os.environ.get('PMP_INTERVAL','0.05'))
gdb.execute('set pagination off'); gdb.execute('set confirm off'); gdb.execute('handle SIGINT stop print nopass')
gdb.execute('set print thread-events off')
state={'done':False}
def ticker():
    time.sleep(0.2)
    while not state['done']:
        try:
            pid=gdb.selected_inferior().pid
            if pid: os.kill(pid, signal.SIGINT)
        except Exception: pass
        time.sleep(INTERVAL)
threading.Thread(target=ticker,daemon=True).start()
gdb.execute('run')
while gdb.selected_inferior().pid:
    try:
        OUT.write('=== SAMPLE\n'+gdb.execute('thread apply all bt 80',to_string=True)); OUT.flush()
        gdb.execute('continue')
    except gdb.error as e:
        OUT.write('ERR %s\n'%e); break
state['done']=True
