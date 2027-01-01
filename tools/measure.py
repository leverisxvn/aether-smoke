"""Run from repository root on Windows after building release drivers and fixture."""
from pathlib import Path
import ctypes as ct
from ctypes import wintypes as wt
import csv, datetime, json, math, os, statistics as st, subprocess as sp, time, sys
from io import StringIO

output=Path(sys.argv[1] if len(sys.argv)>1 else 'results/trial')
output.mkdir(parents=True,exist_ok=True)
native=Path("target/release")
modes=["rust","blood","hybrid","batch"]
def driver(mode, name):
    if mode=="blood":
        return [str(Path("out")/(name+"-blood.exe"))]
    return [str(native/(name+".exe"))]+(["out/motion.dll"] if mode in ("hybrid","batch") else [])+(["--batch"] if mode=="batch" else [])

def percentile(seq,p):
    return sorted(seq)[math.ceil(len(seq)*p/100)-1]

# PDH engine utilization is per process and engine, distinct from the timestamp query.
pdh=ct.WinDLL("pdh")
class Value(ct.Structure):
    _fields_=[('status',wt.DWORD),('number',ct.c_double)]
class Item(ct.Structure):
    _fields_=[('name',wt.LPWSTR),('value',Value)]
def counter():
    q,h=wt.HANDLE(),wt.HANDLE()
    if pdh.PdhOpenQueryW(None,0,ct.byref(q)): return None
    if pdh.PdhAddEnglishCounterW(q,r"\GPU Engine(*)\Utilization Percentage",0,ct.byref(h)):
        pdh.PdhCloseQuery(q)
        return None
    pdh.PdhCollectQueryData(q)
    return q,h
def engines(c,pid):
    if not c or pdh.PdhCollectQueryData(c[0]): return {}
    size,n=wt.DWORD(),wt.DWORD()
    def read(buf):
        return pdh.PdhGetFormattedCounterArrayW(c[1],0x200,ct.byref(size),ct.byref(n),buf)
    read(None)
    if not size.value: return {}
    buf=ct.create_string_buffer(size.value)
    if read(buf): return {}
    items=(Item*n.value).from_buffer(buf)
    return {e.name:e.value.number for e in items if e.name.startswith(f"pid_{pid}_") and e.value.status in (0,1)}

class Memory(ct.Structure):
    _fields_=[('cb',wt.DWORD),('fault',wt.DWORD)]+[(f'm{i}',ct.c_size_t) for i in range(9)]
def cpu_trial(mode):
    proc=sp.Popen(driver(mode,'motion'),stdout=sp.PIPE,creationflags=sp.CREATE_NO_WINDOW)
    data=proc.communicate(timeout=25)[0].decode().strip()
    assert proc.returncode==0,mode
    handle=wt.HANDLE(int(proc._handle))
    stamps=[ct.c_uint64() for _ in range(4)]
    assert ct.windll.kernel32.GetProcessTimes(handle,*map(ct.byref,stamps))
    a,b,k,u=[s.value for s in stamps]
    m=Memory()
    m.cb=ct.sizeof(m)
    ok=ct.windll.psapi.GetProcessMemoryInfo(handle,ct.byref(m),m.cb)
    return [(b-a)/10000,(k+u)/10000,m.m0 if ok else None,data]
def write(name,fields,rows):
    with (output/name).open('w',newline='') as f:
        w=csv.writer(f)
        w.writerow(fields)
        w.writerows(rows)

def run():
    print("CPU",flush=True)
    for mode in modes: cpu_trial(mode)
    cpu=[]
    for r in range(16):
        for j in range(len(modes)):
            mode=modes[(r+j)%len(modes)]
            cpu.append([mode,r,*cpu_trial(mode)])
    write('cpu.csv',['mode','round','wall_ms','cpu_ms','peak_ws','check'],cpu)
    ref=list(map(float,cpu[0][-1].split()))
    assert all(max(abs(x-y) for x,y in zip(map(float,row[-1].split()),ref))<1e-8 for row in cpu)
    d={"cpu":{}, "gpu":{}}
    for mode in modes:
        rows=[x for x in cpu if x[0]==mode]
        d["cpu"][mode]=[st.median([x[i] for x in rows]) for i in (2,3,4)]
    print(d,flush=True)
    metrics=[]
    for gpu in ["intel","nvidia"]:
        env=os.environ.copy()
        env.pop("AETHER_INTEL",None)
        if gpu=="intel": env["AETHER_INTEL"]="1"
        ref=None
        for r in range(len(modes)):
            for j in range(len(modes)):
                mode=modes[(r+j)%len(modes)]
                tag=f"{gpu}-{r}-{mode}"
                path=output/(tag+".csv")
                with path.open('wb') as log:
                    proc=sp.Popen(driver(mode,'field'),env=env,stdout=log,creationflags=sp.CREATE_NO_WINDOW)
                    ctr=counter()
                    samples=[]
                    t0=time.perf_counter()
                    while proc.poll() is None:
                        try: proc.wait(timeout=.5)
                        except sp.TimeoutExpired:
                            elapsed=time.perf_counter()-t0
                            if elapsed>40:
                                proc.kill()
                                raise TimeoutError(tag)
                            samples.append([elapsed,engines(ctr,proc.pid)])
                    if ctr: pdh.PdhCloseQuery(ctr[0])
                    assert proc.returncode==0,(tag,proc.returncode)
                (output/(tag+".json")).write_text(json.dumps(samples,indent=1))
                busy=[sum(v for k,v in s.items() if 'engtype_3D' in k) for t,s in samples if t>=1.5 and t<=6.9 and any("engtype_3D" in k for k in s)]
                meta,dev,*lines=path.read_text().splitlines()
                rows=list(csv.DictReader(lines))
                assert len(rows)==720
                assert dev.startswith("8086" if gpu=="intel" else "10de")
                check=[(x["x"],x["y"],x["split"],x["pixel"]) for x in rows]
                if ref is None: ref=check
                assert ref==check,tag
                g=[float(x['gpu_ms']) for x in rows if float(x['gpu_ms'])>=0]
                fields=["interval_ms","step_us","encode_ms","readback_ms"]
                dt,ctm,start,end,peak,priv=map(float,dev.split(',')[2:])
                values=[[float(x[k]) for x in rows] for k in fields]+[g]
                numbers=[percentile(v,p) for v in values for p in (50,95,99)]
                info=[tag,ctm*100/dt/os.cpu_count(),end/2**20,peak/2**20,priv/2**20,st.mean(busy) if busy else None,len(g),sum(x>1000/120 for x in values[3]),sum(x>12.5 for x in values[0]),*numbers]
                print(info[:9],numbers[-6:],flush=True)
                metrics.append(info)
                write("runs.csv",["trial","cpu_machine_pct","ws_mib","peak_ws_mib","private_mib","engine_3D_pct","gpu_valid","late_readbacks","long_intervals"]+[k+f"_p{p}" for k in fields+["gpu_ms"] for p in (50,95,99)],metrics)
    for gpu in ("intel","nvidia"):
        for mode in modes:
            runs=[x for x in metrics if x[0].startswith(gpu) and x[0].endswith(mode)]
            d["gpu"][gpu+"-"+mode]=[st.median(col) if None not in col else None for col in list(zip(*runs))[1:]]
    header=(output/"runs.csv").read_text().splitlines()[0].split(",")
    write("median.csv",header,[[key,*val] for key,val in d["gpu"].items()])
    (output/"summary.json").write_text(json.dumps(d,indent=2))
if __name__=="__main__": run()
