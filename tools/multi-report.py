"""Summarize the concurrent four-profile benchmark without summing independent peaks."""
import csv, sys, os
from collections import Counter
from pathlib import Path
from statistics import median

eco = '--eco' in sys.argv
manual = '--manual' in sys.argv
root = Path('results/eco' if eco else 'results/manual' if manual else 'results/multi')
root = Path(os.environ.get('AETHER_RESULTS',root))

if '--verify-suite' in sys.argv:
    if not eco:
        raise SystemExit('Use --verify-suite with --eco and AETHER_RESULTS pointing at the eco directory')
    routes={(browser,str(profile)) for browser in ['chrome','edge'] for profile in [2,3]}
    def verify(folder,groups,markers):
        log=(root.parent/folder/'run.txt').read_text(encoding='utf8').splitlines()
        for marker in markers:
            assert marker in log,(folder,marker)
        events=[line.split() for line in log if line.startswith('received ')]
        if folder=='cancel':
            # Esc cancels the foreground request. Eco may resume other dirty
            # profiles until the next F8 obtains the queue.
            resumed=events[6:-4]
            assert all(e[5:]==['auto','True'] for e in resumed),resumed
            resumed_routes={(e[2],e[4]) for e in resumed}
            assert len(resumed_routes)==len(resumed) and resumed_routes<=routes
            assert (events[5][2],events[5][4]) not in resumed_routes
            print('Eco resumed',len(resumed),'other profiles after Esc')
            events=events[:6]+events[-4:]
        for op,n in groups:
            batch,events=events[:n],events[n:]
            assert len(batch)==n and all(e[5:]==[op,'True'] for e in batch),(folder,op,batch)
            actual=Counter((e[2],e[4]) for e in batch)
            assert set(actual)<=routes and len(actual)==n,(folder,op,actual)
        assert not events,(folder,events)
        print('Verified',folder,sum(n for _,n in groups),'profile responses')
    restore=('restore',4)
    save=('save',4)
    verify('eco',[restore,('auto',4),restore,save,restore],['PASS Eco cold, autosave, restart, F8, warm'])
    verify('edge',[restore],['Edge startup attempt 2','PASS delayed Edge, CPU load and unclaimed retry'])
    verify('priority',[restore,('auto',1),save],['PASS F8 during Eco, one automatic page, four checkpoints, no queued duplicates'])
    verify('cancel',[restore,('auto',1),('save',1),save],['PASS Esc during claimed F8, single checkpoint, reply drained',
        'PASS next F8 confirmed all four profiles after cancellation'])
    assert all((root/(name+'.csv')).is_file() for name in ('active','cold','auto','restart','save','warm'))

def samples(name):
    with (root / (name + '.csv')).open(newline='') as f:
        return list(csv.DictReader(f))

for phase in (['cold', 'auto', 'restart', 'save','warm'] if eco else ['cold', 'save', 'restart', 'warm'] if manual else ['cold', 'warm']):
    if eco and not (root/(phase+'.csv')).exists():
        print(phase,'unavailable')
        continue
    rows = samples(phase)
    if phase == 'warm' and not manual and not eco:
        print('warm before CDP peak MiB', round(max(float(r['total_ws']) for r in rows if float(r['s']) < 5), 2))
    peak = max(rows, key=lambda r: float(r['total_ws']))
    print(phase, 'peak MiB', round(float(peak['total_ws']), 2), 'at', peak['s'],
          's, sampled bridge peak', round(max(float(r['bridges']) for r in rows), 2))
    if eco:
        pages=['page'+str(n) for n in range(1,5)]
        for row in rows:
            total=sum(float(row[k]) for k in ['bar','bridges',*pages])
            assert abs(total-float(row['total_ws']))<.01,phase
        simultaneous=max(sum(float(row[k])>0 for k in pages) for row in rows)
        print('  at peak: bar %.2f, bridge %.2f, renderer %.2f MiB; max simultaneous renderer count %d' % (
            float(peak['bar']),float(peak['bridges']),sum(float(peak[k]) for k in pages),simultaneous))
if eco:
    for key in ['total_ws','total_uss']:
        values=[float(r[key]) for r in samples('active')]
        assert len(values)==12
        print('active',key,'median',round(median(values),2),'max',round(max(values),2))
    sys.exit()
for phase in (['after restore', 'after warm'] if manual else ['groups', 'bar']):
    rows = [r for r in samples('active') if r['phase'] == phase]
    assert len(rows) == 12
    for key in (['total_ws', 'total_uss'] if manual else ['bar_ws', 'total_ws', 'total_uss']):
        values = [float(r[key]) for r in rows]
        print(phase, key, 'median', round(median(values), 2), 'max', round(max(values), 2))
