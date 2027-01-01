"""Audit submitted frame intervals after isolated runs. No inference of displayed FPS."""
import csv
import math
import re
from pathlib import Path
import sys

out=Path('results/os1100')
problems=[]
rows=[]
def read(name):
    return (out/name).read_text(encoding="utf8")
def quantile(values,p):
    return sorted(values)[math.ceil(len(values)*p)-1]
def verify(label,ok):
    print('PASS' if ok else 'FAIL',label)
    if not ok:problems.append(label)

def audit(name,samples,hz,seconds):
    [(first,t0),*_,(last,t1)]=samples
    duration=(t1-t0)/1000
    gaps=[b-a for (i,a),(j,b) in zip(samples,samples[1:]) if j==i+1]
    rate=(last-first)/duration
    period=1000/hz
    late=sum(t>1.5*period for t in gaps)
    p50,p95,p99=[quantile(gaps,p) for p in (.5,.95,.99)]
    rows.append([name,round(hz,4),round(duration,3),round(rate,3),len(gaps),last-first-len(gaps),
        *[round(x,3) for x in (p50,p95,p99,max(gaps))],late])
    verify(name+' sample coverage',duration>=seconds*.95 and len(gaps)>=.98*(last-first) and min(gaps)>0)
    verify(name+' submission rate',.98*hz<=rate<=1.02*hz)
    verify(name+' longest submission gap under four periods',max(gaps)<4*period)
    verify(name+' p95 within 1.25 periods and fewer than 1% gaps over 1.5 periods',p95<=1.25*period and late<len(gaps)*.01)
for mode in ('recovery','volume','silver','nvidia','intel','eco'):
    log=read(mode+'/run.txt')
    hz=screen_hz=float(re.search(r'Monitor Hz ([0-9.]+)',log)[1])
    if mode=='eco':
        hz/=max(1,math.floor(hz/30+.5))
    for lane in ('smoke','stir','dock','lens'):
        samples=[(int(r["commit"]),int(r["us"])/1000) for r in csv.DictReader(read(f'{mode}/{lane}.csv').splitlines())]
        # Energy saver limits the plume independently of the retained icon plane.
        audit(mode+'-'+lane,samples,screen_hz if lane=='lens' else hz,30 if mode in ('recovery','intel') else 3)
    if mode in ('recovery','intel','eco'):
        # A panel of smoke comes and goes, again and again. The energy saver
        # draws it at half the rate of the display, and the room more slowly.
        ticks=[(int(r["commit"]),int(r["us"])/1000) for r in csv.DictReader(read(mode+'/open.csv').splitlines())]
        marks=[int(r["us"])/1000 for r in csv.DictReader(read(mode+'/marks.csv').splitlines())]
        period=1000/screen_hz*(2 if mode=='eco' else 1)
        took=[(y-x)/(j-i) for t in marks for (i,x),(j,y) in zip(ticks,ticks[1:]) if t<=x<t+500]
        print(mode,'panels in motion, ms per frame: p50 %.2f p95 %.2f max %.2f'%(quantile(took,.5),quantile(took,.95),max(took)))
        verify(mode+' panels move at the pace of the display',len(marks)>=8 and quantile(took,.5)<1.1*period)
        verify(mode+' panels never stand still for 45 ms',quantile(took,.95)<2*period and max(took)<45)
bar=next(csv.DictReader(read('bar-soak/bar.csv').splitlines()))
frames=list(csv.DictReader(read('bar-soak/bar.csv.frames.csv').splitlines()))
verify("all Bar draws accounted for",len(frames)==int(bar['renders']))
hz=float(bar["target_hz"])
audit("Bar",[(i,float(r["t_ms"])) for i,r in enumerate(frames)],hz,90)
latency=[float(r['post_to_submit_ms']) for r in frames if r['post_to_submit_ms']]
verify("synthetic input p95 under two refresh periods",len(latency)>800 and quantile(latency,.95)<2000/hz)
with (out/'timing.csv').open('w',newline='') as file:
    w=csv.writer(file)
    w.writerow('scene,target_hz,seconds,submits_per_s,intervals,unobserved_intervals,p50_ms,p95_ms,p99_ms,max_ms,over_1_5_periods'.split(','))
    w.writerows(rows)
verify("F6 changes and handles", "PASS bounded residency and handles" in read('cycles/run.txt'))
for recovery in ('exit','host','crash','hang'):
    verify('recovery '+recovery, 'PASS restored '+recovery in read('recovery/run.txt'))
verify("all three finishes, Start and held key", "PASS F8" in read("minimal/run.txt"))
peaks=[]
for mode in ('recovery','nvidia','intel','eco','static'):
    peak=float(re.search(r'Replacement sampled peak MiB ([0-9.]+)',read(mode+'/run.txt'))[1])
    peaks.append(peak)
    print('MEMORY',mode,'peak WS MiB',peak,'within 50 MiB' if peak<=50 else 'OVER 50 MiB')
if '--require-memory' in sys.argv:
    verify("combined sampled peaks at most 50 MiB",max(peaks)<=50)
if problems:sys.exit(1)
