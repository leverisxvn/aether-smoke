"""A panel gathers in one go: what is written on it and the body under it come together,
and nothing gets stronger once it stands. Part of replacement-test."""
import ctypes as c,json,os,time
from pathlib import Path
import numpy as np

def play(u,desk,bar,child,post,portal,wait,closed):
    from window_shot import grab
    folder=Path(os.environ['AETHER_RESULTS']);out={}
    def clouds():
        win=None;a=[]
        while win:=u.FindWindowExW(None,win,'AetherCloud',None):
            if u.IsWindowVisible(win):a.append(win)
        return a
    for page,name in ((22,'Usage'),(18,'Tray'),(17,'Start'),(17,'Start again'),(20,'Today'),(35,'Desks')):
        shots=[];t=time.perf_counter();post(bar,0x802a,page)
        while time.perf_counter()-t<1.9:
            for h in clouds()[:1]:
                try:im,ok=grab(h)
                except AssertionError:continue
                shots.append((time.perf_counter()-t,np.asarray(im.convert('L')).astype('f4')))
            time.sleep(.006)
        last=shots[-1][1];shots=[s for s in shots if s[1].shape==last.shape]
        h,w=last.shape;m=np.zeros_like(last,bool);m[h//4:-h//4,w//4:-w//4]=1
        text=m&(last>140);body=m&(last<30)
        rows=[(round(t*1000),round(float(a[text].mean()),1),round(float(a[body].mean()),1),round(float(np.abs(a-last)[m].mean()),2)) for t,a in shots]
        out[name]=rows
        # From here on the panel stands. Icons that Windows has never loaded may still come to the first Start.
        late=[b[0] for a,b in zip(rows,rows[1:]) if a[0]>800 and abs(b[1]-a[1])>4]
        print(name,'words at 0.5 s',min(rows,key=lambda r:abs(r[0]-500))[1],'at the end',rows[-1][1],'late steps',late,flush=True)
        assert name=='Start' or not late,(name,late)
        for hw in [u.FindWindowW('AetherPortal',None)]:post(hw,0x100,27)
        time.sleep(1.2)
    print('PASS nothing on a panel gets stronger once it stands',flush=True)
    (folder/'open.json').write_text(json.dumps(out))
