"""Native, non-activating Lab window. Each trial closes itself. Run after measure.py."""
import csv, time, ctypes as ct, subprocess as sp, sys
from pathlib import Path
from measure import engines, counter, pdh, wt, Memory, percentile
dest=Path(sys.argv[1] if len(sys.argv)>1 else "results/v02")
dest.mkdir(parents=True,exist_ok=True)
exe="target/release/aether-lab.exe"
def sample(proc):
    h=wt.HANDLE(int(proc._handle))
    stamps=[ct.c_uint64() for _ in range(4)]
    assert ct.windll.kernel32.GetProcessTimes(h,*map(ct.byref,stamps))
    m=Memory()
    m.cb=ct.sizeof(m)
    assert ct.windll.psapi.GetProcessMemoryInfo(h,ct.byref(m),m.cb)
    return sum(x.value for x in stamps[2:])/10000,m.m1/2**20,m.m8/2**20,m.m0/2**20
def run(tag,*args):
    path=dest/f"{tag}.csv"
    p=sp.Popen([exe,"--profile",str(path),*args])
    c=counter()
    t0=time.perf_counter()
    records=[]
    while p.poll() is None:
        try: p.wait(timeout=.5)
        except sp.TimeoutExpired:
            t=time.perf_counter()-t0
            if t>(85 if "--soak" in args else 30):
                p.kill()
                raise TimeoutError(tag)
            eng=engines(c,p.pid)
            val=[v for k,v in eng.items() if "engtype_3D" in k]
            records.append([t,*sample(p),max(val) if val else None])
    if c:pdh.PdhCloseQuery(c[0])
    assert p.returncode==0 and path.is_file(),tag
    with (dest/f"{tag}-counters.csv").open("w",newline="") as f:
        out=csv.writer(f)
        out.writerow(["t_s","cpu_ms_cumulative","ws_mib","private_mib","peak_ws_mib","busiest_3D_engine_pct"])
        out.writerows(records)
    if "--soak" in args: return
    if "--idle" in args: print(path.read_text(),flush=True);return
    data=list(csv.DictReader(path.read_text().splitlines()[2:]))
    rows=[r for r in data if 500<=float(r["t_ms"])<4000]
    events=[float(r["post_to_present_return_ms"]) for r in data if r["post_to_present_return_ms"]]
    intervals=[float(r["interval_ms"]) for r in rows]
    print(tag,len(rows),len(events),flush=True)
    return [tag,len(rows),len(events),*[percentile(seq,q) for seq in (intervals,events) for q in (50,95,99)],sum(x>16.667 for x in intervals)]
if __name__=="__main__":
    profiles=[]
    for tag,flags in [("default",[]),("eco",["--eco","--low"]),("intel",["--intel"]),("nvidia",["--nvidia"])]:
        profiles.append(run(tag,"--pulse",*flags))
    with (dest/"summary.csv").open("w",newline="") as f:
        out=csv.writer(f)
        out.writerow(["tag","frames","messages","interval_p50_ms","interval_p95_ms","interval_p99_ms","message_p50_ms","message_p95_ms","message_p99_ms","over_16_67"])
        out.writerows(profiles)
    run("idle","--idle")
    run("bar","--bar","--idle")
    run("soak","--soak")
