"""Measure the most active engine attributed to the child process through PDH."""
import os
import sys
import math
import csv
import time
import psutil
import statistics
from pathlib import Path

class Power:
    """Package and integrated graphics power in watts, from the RAPL meters."""
    def __init__(self,pdh):
        import ctypes as ct
        from ctypes import wintypes as wt
        self.pdh,self.ct,self.query=pdh,ct,wt.HANDLE()
        self.items={}
        pdh.PdhOpenQueryW(None,0,ct.byref(self.query))
        for name in ('PKG','PP1'):
            h=wt.HANDLE()
            path='\\Energy Meter(RAPL_Package0_%s)\\Power'%name
            if not pdh.PdhAddEnglishCounterW(self.query,path,0,ct.byref(h)):self.items[name]=h
        pdh.PdhCollectQueryData(self.query)
    def read(self):
        from measure import Value
        if self.pdh.PdhCollectQueryData(self.query):return {}
        out={}
        for name,h in self.items.items():
            v=Value()
            if not self.pdh.PdhGetFormattedCounterValue(h,0x200,None,self.ct.byref(v)) and v.status in (0,1):out[name]=v.number/1000
        return out
def sample(desk,size,scale,host,child,frames,post):
    result=Path(os.environ['AETHER_RESULTS'])
    args=sys.argv
    try:
        # measure.py uses argv[1] as its default output root on import.
        sys.argv=[args[0],str(result)]
        from measure import counter,engines,pdh
    finally:
        sys.argv=args
    query=counter()
    if not query:
        raise RuntimeError("GPU Engine counters unavailable")
    def cpu():
        return sum(sum(p.cpu_times()[:2]) for p in (host,child))
    power=Power(pdh)
    # A second chip has a meter of its own.
    import shutil,subprocess,threading
    large=[]
    smi=shutil.which('nvidia-smi')
    if smi:
        smi=subprocess.Popen([smi,'--query-gpu=power.draw','--format=csv,noheader,nounits','-lms','500'],
            stdout=subprocess.PIPE,text=True,creationflags=0x08000000)
        def listen():
            for line in smi.stdout:
                try:large.append(float(line))
                except ValueError:pass
        threading.Thread(target=listen,daemon=True).start()
    try:
        # Condensation and the first light are over after three seconds.
        time.sleep(3)
        with (result/'engines.csv').open('w',newline='') as f:
            writer=csv.writer(f)
            writer.writerow(['stage','s','submits','peak_engine_pct','engine','ws_mib'])
            for stage in ('idle','field','stir','dock'):
                t=time.perf_counter()
                base=frames()
                begin=cpu()
                probes=[]
                watts=[]
                first=len(large)
                power.read()
                engines(query,child.pid)
                for i in range(1,15):
                    while (dt:=time.perf_counter()-t)<i*.5:
                        if stage!='idle':
                            x=size.right*.5+170*scale*math.sin(dt*7)
                            y=size.bottom*.52 if stage=='field' else size.bottom-42*scale
                            if stage=='stir':
                                # Fast circles wind the smoke up, which costs the most.
                                x=size.right*(.58+.17*math.cos(dt*9.6))
                                y=size.bottom*(.50+.25*math.sin(dt*9.6))
                            post(desk,512,0,int(x)+(int(y)<<16))
                        time.sleep(.004)
                    data=engines(query,child.pid)
                    watts.append(power.read())
                    if data:
                        engine=max(data,key=data.get)
                        utilization=data[engine]
                        probes.append(utilization)
                        writer.writerow([stage,round(dt,4),frames()-base,round(utilization,3),engine.split('_engtype_')[-1],round((host.memory_info().rss+child.memory_info().rss)/2**20,3)])
                duration=time.perf_counter()-t
                print(stage,'submits/s',round((frames()-base)/duration,2),
                    'peak engine sample count',len(probes),'median %',round(statistics.median(probes),3) if probes else 'NA',
                    *[x for name in power.items for x in (name+' W',round(statistics.median(v.get(name,0) for v in watts),2))],
                    *(['NVIDIA W',round(statistics.median(large[first:]),2)] if large[first:] else []),
                    'CPU % of machine',round(100*(cpu()-begin)/(psutil.cpu_count()*duration),3),flush=True)
    finally:
        if smi:smi.kill()
        pdh.PdhCloseQuery(query[0])
