"""Windows 11 output telemetry only, never an app-specific FPS counter.
Reads compositor timing, with no screen capture, tracing service or mode change.
"""
import csv
import ctypes as c
import sys
import statistics
import time
from collections import defaultdict
from pathlib import Path

u32, u64 = c.c_uint32, c.c_uint64
class Frame(c.Structure):
    _fields_=[("start",u64),("target",u64),("period",u64)]
class Target(c.Structure):
    _fields_=[("display",u32*2),("render",u32*2),("source",u32),("target",u32),("key",u32)]
class Stats(c.Structure):
    _fields_=[("present",u32),("refresh",u32),("virtual",u32),("time",u64)]
class Output(c.Structure):
    _fields_=[("pending",u32),("present",u64),("period",u64),("presented",Stats),("completed",Stats)]

def main():
    folder=Path(sys.argv[1] if len(sys.argv)>1 else "results/os1100")
    folder.mkdir(exist_ok=True,parents=True)
    api=c.WinDLL("dcomp")
    try:
        frame_id=api.DCompositionGetFrameId
        stats=api.DCompositionGetStatistics
        output=api.DCompositionGetTargetStatistics
    except AttributeError:
        print("No Windows 11 compositor statistics available.")
        return
    frame_id.argtypes=[u32,c.POINTER(u64)]
    stats.argtypes=[u64,c.POINTER(Frame),u32,c.POINTER(Target),c.POINTER(u32)]
    output.argtypes=[u64,c.POINTER(Target),c.POINTER(Output)]
    freq=c.c_longlong()
    assert c.windll.kernel32.QueryPerformanceFrequency(c.byref(freq))
    latest=u64()
    assert frame_id(2,c.byref(latest))==0
    prev=latest.value
    end=time.monotonic()+5
    targets=(Target*16)()
    by_display=defaultdict(list)
    while time.monotonic()<end:
        time.sleep(.035)
        if frame_id(2,c.byref(latest))!=0:
            continue
        for i in range(prev+1,latest.value+1):
            clock,n=Frame(),u32()
            if stats(i,c.byref(clock),len(targets),targets,c.byref(n))!=0:
                continue
            for t in targets[:n.value]:
                o=Output()
                if output(i,c.byref(t),c.byref(o))==0:
                    by_display[t.key].append([i,clock.start,clock.target,clock.period,o.pending,o.present,o.period,o.completed.virtual,o.completed.present,o.completed.refresh,o.completed.time])
        prev=latest.value
    lines=[f"System compositor only. QPC frequency {freq.value}."]
    for index,rows in enumerate(by_display.values()):
        with (folder/f"clock-{index}.csv").open("w",newline="") as f:
            w=csv.writer(f)
            w.writerow("id,start,target,frame_period,pending,present,vblank,virtual,completed,refresh,qpc".split(","))
            w.writerows(rows)
        usable=[r for r in rows if r[-1]>0]
        if len(usable)<2:continue
        a,b=usable[0],usable[-1]
        dt=(b[-1]-a[-1])/freq.value
        if dt<=0: continue
        periods=[r[6] for r in usable if r[6]>0]
        if not periods: continue
        vblank=statistics.median(periods)
        lines.append(f"Target {index} measured {dt:.3f}s, {len(rows)} samples, median vblankDuration {vblank} ticks ({freq.value/vblank:.3f} Hz), {(b[-3]-a[-3])/dt:.3f} completed presents/s across DWM")
    if len(lines)==1:
        lines.append("No usable per-target completions in the interval.")
    (folder/"clock.txt").write_text("\n".join(lines)+"\n")
    print(*lines,sep="\n")
if __name__=="__main__":
    main()
