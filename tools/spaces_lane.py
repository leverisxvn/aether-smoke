"""A place is put away as smoke and called back, many times. Part of replacement-test."""
import ctypes as c,ctypes.wintypes as w,json,os,random,shutil,statistics,subprocess,time,psutil
from pathlib import Path
from reach_lane import Reader

def play(u,desk,bar,child,post,portal,wait,closed,home):
    from window_shot import stack
    folder=Path(os.environ['AETHER_RESULTS']);r=Reader()
    root=Path('out/desktest').resolve();assert root.name=='desktest';root.mkdir(exist_ok=True)
    first=root/'Paper1.exe'
    subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe','/platform:x64','/codepage:65001',
        '/out:'+str(first),'/r:System.Windows.Forms.dll','/r:System.Drawing.dll',str(Path(__file__).with_name('Paper.cs'))],check=True)
    names=[f'Paper{n}' for n in (1,2,3,4)];exes=[root/(n+'.exe') for n in names]
    for e in exes[1:]:shutil.copy(first,e)
    def papers():
        return [p for p in psutil.process_iter(['exe']) if p.info['exe'] and Path(p.info['exe']) in exes]
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    find=lambda n:u.FindWindowW(None,n)
    def rect(h):
        a=w.RECT();u.GetWindowRect(w.HWND(h),c.byref(a));return a.left,a.top,a.right,a.bottom
    def up():return all((h:=find(n)) and u.IsWindowVisible(h) and not u.IsIconic(h) for n in names)
    def down():return all((h:=find(n)) and u.IsIconic(h) for n in names)
    def places():return [rect(find(n)) for n in names]
    def until(test,most=12):
        t=time.perf_counter()
        while not test():
            assert time.perf_counter()-t<most,([(n,find(n),find(n) and u.IsIconic(find(n))) for n in names]);time.sleep(.004)
        return time.perf_counter()-t
    def toggle():post(bar,0x802a,55)
    def clouds():
        win=None;out=[]
        while win:=u.FindWindowExW(None,win,'AetherCloud',None):
            if u.IsWindowVisible(win):out.append(win)
        return out
    def shot(name):stack([(desk,None),*[(h,None) for h in clouds()]],folder/name)
    def calm():until(lambda:not clouds(),6)
    def list_(h):return [p['name'] for p in r.ask('list',h)['parts']]
    def has(h,word):return lambda:any(word in n for n in list_(h))
    def film(tag,moments):
        toggle();t=time.perf_counter()
        for m in moments:
            time.sleep(max(0,m-(time.perf_counter()-t)));shot(f'{tag}-{m:.2f}.png')
    assert not papers(),'an old paper still lies there'
    try:
        for e in exes:subprocess.Popen([str(e)],cwd=root)
        until(up)
        wide=u.GetSystemMetrics(0);high=u.GetSystemMetrics(1)
        spots=[(.05,.08,.36,.46),(.30,.34,.36,.48),(.62,.08,.33,.42),(.68,.44,.27,.38)]
        for n,(x,y,a,b) in zip(names,spots):
            u.SetWindowPos(find(n),0,int(x*wide),int(y*high),int(a*wide),int(b*high),0x14)
        time.sleep(.6);old=places()
        post(bar,0x802a,35);h=portal('Desks');wait(has(h,'Paper4'))
        r.ask('press',h,'Chọn tất cả');time.sleep(.3);r.ask('press',h,'Bàn 1')
        file=home/'AetherSmoke/workspaces/desk-1-v1.json';wait(file.exists);wait(has(h,'4 cửa sổ đang mở'))
        rows=json.loads(file.read_text(encoding='utf8'));assert len(rows)==4 and all(x.get('token') for x in rows)
        stack([(desk,None),(clouds()[0],None)],folder/'panel.png')
        post(h,0x100,27);closed();calm()
        # One of them has moved since. It comes back to where it was seen last.
        u.SetWindowPos(find('Paper2'),0,int(.33*wide),int(.30*high),int(.36*wide),int(.48*high),0x14);time.sleep(.3)
        bounds=lambda:[x['bounds'] for x in json.loads(file.read_text(encoding='utf8'))];kept=bounds()
        old=places();film('out',(.12,.4,.62,.85,1.2));until(down);calm();until(lambda:bounds()!=kept,4)
        assert all(x.get('token') for x in json.loads(file.read_text(encoding='utf8')))
        film('in',(.2,.42,.62,.9));until(up);time.sleep(.6);assert places()==old,(places(),old);calm()
        print('PASS a place goes up in smoke and comes back as it was',flush=True)
        before=child.memory_full_info().uss/2**20
        gone,back=[],[]
        for n in range(20):
            toggle();gone.append(until(down));time.sleep((.05,.3,.8)[n%3])
            toggle();back.append(until(up));time.sleep((.05,.3,.8)[n//3%3])
            assert len(papers())==4 and child.is_running()
        until(lambda:places()==old,4);calm()
        now=child.memory_full_info().uss/2**20
        ms=lambda v:[round(1000*x) for x in (statistics.median(v),max(v))]
        print('PASS 20 times away and back without a loss. ms p50/max away',*ms(gone),'back',*ms(back),'USS',round(before,1),'->',round(now,1),flush=True)
        assert now-before<14,(before,now)
        # Closed, to give memory back. The programs are gone, and all of them come again.
        post(bar,0x802a,35);h=portal('Desks');wait(has(h,'4 cửa sổ đang mở'))
        r.ask('press',h,next(n for n in list_(h) if n.startswith('Thêm')));wait(has(h,'Cất và đóng'))
        r.ask('press',h,next(n for n in list_(h) if 'Cất và đóng' in n))
        until(lambda:not papers());calm()
        t=time.perf_counter();toggle();time.sleep(.7);shot('reopen.png');until(up,14);until(lambda:places()==old,8)
        print('PASS closed programs came back to their places after',round(time.perf_counter()-t,1),'s',flush=True);calm()
        # The desktop, and everything back.
        post(bar,0x802a,15);until(down);time.sleep(.45);shot('desktop.png');calm();post(bar,0x802a,15);until(up)
        until(lambda:places()==old,4);print('PASS the desktop and back',flush=True)
        # In great haste, at any moment, and with a panel between.
        dice=random.Random(7)
        for n in range(40):
            post(bar,0x802a,dice.choice((55,55,55,15,35,17)));time.sleep(dice.choice((.02,.06,.15,.4)))
        time.sleep(2.4)
        for _ in range(4):
            if (h:=u.FindWindowW('AetherPortal',None)) and u.IsWindowVisible(h):post(h,0x100,27);time.sleep(.4)
        closed();assert len(papers())==4 and child.is_running() and all(find(n) for n in names)
        if not up():
            toggle();time.sleep(1.6)
            if not up():toggle()
        until(up);print('PASS in great haste nothing is lost',flush=True);calm()
    finally:
        r.close()
        for p in papers():p.kill()
