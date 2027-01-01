"""Only run under isolated-multi. Stub taskbar belongs to the test desktop."""
from pathlib import Path
import sys
import json
import ctypes as c,ctypes.wintypes as w,math,os,psutil,subprocess,time,tempfile
u=c.WinDLL('user32',use_last_error=True)
u.SetThreadDpiAwarenessContext(c.c_void_p(-4))
k=c.WinDLL('kernel32')
u.GetThreadDesktop.restype=w.HANDLE
u.GetUserObjectInformationW.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD,c.POINTER(w.DWORD)]
name=c.create_unicode_buffer(256)
assert u.GetUserObjectInformationW(u.GetThreadDesktop(k.GetCurrentThreadId()),2,name,c.sizeof(name),c.byref(w.DWORD()))
assert name.value.startswith("AetherTest")
u.FindWindowW.restype=w.HWND
u.FindWindowExW.argtypes=[w.HWND,w.HWND,w.LPCWSTR,w.LPCWSTR]
u.FindWindowExW.restype=w.HWND
assert not u.FindWindowW("Shell_TrayWnd",None) and not u.FindWindowW("AetherShellHost",None)
class WndClass(c.Structure):
    _fields_=[("style",w.UINT),("proc",c.c_void_p),("extra",c.c_int),("bytes",c.c_int),("inst",w.HINSTANCE),("icon",w.HICON),("cursor",w.HANDLE),("bg",w.HBRUSH),("menu",w.LPCWSTR),("cls",w.LPCWSTR)]
k.GetModuleHandleW.restype=w.HMODULE
wc=WndClass(proc=c.cast(u.DefWindowProcW,c.c_void_p),inst=k.GetModuleHandleW(None),cls="Shell_TrayWnd")
assert u.RegisterClassW(c.byref(wc))
u.CreateWindowExW.restype=w.HWND
u.IsWindowVisible.argtypes=[w.HWND]
u.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
u.DestroyWindow.argtypes=[w.HWND]
u.ShowWindow.argtypes=[w.HWND,c.c_int]
stub=u.CreateWindowExW(0,wc.cls,"Aether test",0x90000000,0,0,100,30,None,None,None,None)
assert stub and u.IsWindowVisible(stub)
rooms='--rooms' in sys.argv
if rooms:
    # The taskbar of the other screens is a window of its own.
    wc2=WndClass(proc=wc.proc,inst=wc.inst,cls="Shell_SecondaryTrayWnd")
    assert u.RegisterClassW(c.byref(wc2))
    side=u.CreateWindowExW(0,wc2.cls,"Aether test",0x90000000,0,40,100,30,None,None,None,None)
    assert side and u.IsWindowVisible(side)
graphics='--gpu-test' in sys.argv
resident='--resident-test' in sys.argv
baseline=(graphics or resident or '--shot' in sys.argv or '--trial' in sys.argv) and '--baseline' in sys.argv
exe=Path(os.environ.get("AETHER_BASE","out/base30")+"/Aether Shell.exe" if baseline else "out/shell/Aether Shell.exe").resolve(strict=True)
print('Program',exe,flush=True)
def wait(f,seconds=14):
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        msg=w.MSG()
        while u.PeekMessageW(c.byref(msg),None,0,0,1):
            u.TranslateMessage(c.byref(msg))
            u.DispatchMessageW(c.byref(msg))
        if value:=f():return value
        time.sleep(.02)
    raise TimeoutError(f)
def make_home(tmp):
    # The limits of AI tools come from files in the home folder. Never the real one.
    import json
    from datetime import datetime,timedelta,timezone
    home=Path(tmp)/'home'
    now=datetime.now(timezone.utc)
    iso=lambda t:t.strftime('%Y-%m-%dT%H:%M:%S.000Z')
    logs=home/'.codex/sessions'/now.strftime('%Y/%m/%d')
    logs.mkdir(parents=True)
    limit=lambda used,minutes:dict(used_percent=used,window_minutes=minutes,resets_at=int(now.timestamp())+7200)
    line=dict(timestamp=iso(now),type='event_msg',payload=dict(type='token_count',rate_limits=dict(
        limit_id='codex',primary=limit(18.0,300),secondary=limit(8.0,10080),plan_type='plus')))
    (logs/'rollout-test.jsonl').write_text(json.dumps(line,separators=(',',':'))+'\n')
    one=lambda i,plan,ago:dict(id=f'id-{i}',name=f'nobody{i}@example.test',plan_type=plan,
                               last_used_at=iso(now-timedelta(hours=ago)),auth_data=dict(tokens='not-a-token'))
    (home/'.codex-switcher').mkdir()
    (home/'.codex-switcher/accounts.json').write_text(json.dumps(dict(version=1,active_account_id='id-0',
        accounts=[one(0,'plus',1),*(one(i,'team',9+i) for i in range(1,9))])))
    cached=dict(utilization=36.0,resets_at=iso(now+timedelta(hours=2)))
    (home/'.claude.json').write_text(json.dumps(dict(cachedUsageUtilization=dict(
        fetchedAtMs=int(now.timestamp()*1000),utilization=dict(five_hour=cached,seven_day=cached)))))
    return str(home)
def screens():
    """Place and number of every screen, the main one first."""
    class Dev(c.Structure):
        _fields_=[("cb",w.DWORD),("name",w.WCHAR*32),("text",w.WCHAR*128),("flags",w.DWORD),("id",w.WCHAR*128),("key",w.WCHAR*128)]
    class Info(c.Structure):
        _fields_=[("cb",w.DWORD),("area",w.RECT),("work",w.RECT),("flags",w.DWORD),("name",w.WCHAR*32)]
    out=[]
    @c.WINFUNCTYPE(w.BOOL,w.HMONITOR,w.HDC,c.POINTER(w.RECT),w.LPARAM)
    def visit(m,dc,r,l):
        i=Info(cb=c.sizeof(Info))
        assert u.GetMonitorInfoW(w.HMONITOR(m),c.byref(i))
        d=Dev(cb=c.sizeof(Dev))
        name=d.id if u.EnumDisplayDevicesW(i.name,0,c.byref(d),1) and d.id else i.name
        mark=2166136261
        for ch in name:mark=((mark^ord(ch))*16777619)&0xffffffff
        out.append(((i.area.left,i.area.top,i.area.right,i.area.bottom),mark or 1,i.flags&1))
        return 1
    u.EnumDisplayMonitors(None,None,visit,0)
    return sorted(out,key=lambda s:-s[2])
def many_screens(tmp,desk,bar,post,mode_ok):
    """Smoke on every screen, the strip on any of them, windows stay in front."""
    all_=screens()
    print('Screens',[s[0] for s in all_],flush=True)
    def at(h):
        r=w.RECT()
        u.GetWindowRect(w.HWND(h),c.byref(r))
        return r.left,r.top,r.right,r.bottom
    def every(cls):
        out,h=[],None
        while h:=u.FindWindowExW(None,h,cls,None):
            if u.IsWindowVisible(h):out.append(h)
        return out
    def order():
        out=[]
        @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
        def visit(h,l):
            out.append(h)
            return 1
        u.EnumWindows(visit,0)
        return out
    def settled(home):
        return lambda:at(desk)==home and sorted(map(at,every('AetherRoom')))==sorted(s[0] for s in all_ if s[0]!=home)
    main=all_[0][0]
    wait(settled(main))
    if len(all_)>1:wait(lambda:not u.IsWindowVisible(side))
    print('PASS smoke on',len(all_),'screens',flush=True)
    if len(all_)<2:print('NOT TRIED two screens: only one is connected',flush=True)
    # A window of somebody else, and presses beside it.
    plain=u.CreateWindowExW(0,"Shell_SecondaryTrayWnd","A window",0x90000000,main[0]+300,main[1]+200,400,300,None,None,None,None)
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    assert u.SetWindowPos(plain,0,0,0,0,0,0x13)
    u.SetForegroundWindow.argtypes=[w.HWND]
    for target in [desk,*every('AetherRoom')]:
        for m,v in ((512,0),(513,1),(514,0)):post(target,m,v,60+(60<<16))
        u.SetForegroundWindow(target)
        wait(lambda:mode_ok())
        time.sleep(.3)
        z=order()
        assert z.index(plain)<z.index(target),'the desktop came in front'
    u.DestroyWindow(plain)
    print('PASS windows stay in front of the smoke',flush=True)
    # A hand on another screen. That one and the desktop share the time of a frame.
    hz=u.GetPropW(desk,'Aether.Refresh.MilliHz')/1000
    for target in every('AetherRoom'):
        l,t,r,b=at(target)
        ticks,began,moved=[],time.perf_counter(),0
        while (now:=time.perf_counter()-began)<4:
            if now-moved>.003:
                x,y=(r-l)*(.5+.3*math.cos(now*7)),(b-t)*(.5+.3*math.sin(now*7))
                post(target,512,0,int(x)+(int(y)<<16));moved=now
            n=u.GetPropW(desk,'Aether.Vapor.Frames')
            if now>.6 and (not ticks or n>ticks[-1][0]):
                ticks.append((n,u.GetPropW(desk,'Aether.Vapor.CommitUs')))
            time.sleep(.001)
        gaps=sorted((y-x)/1000 for (m,x),(n,y) in zip(ticks,ticks[1:]) if n==m+1)
        rate=(ticks[-1][0]-ticks[0][0])*1e6/(ticks[-1][1]-ticks[0][1])
        p=lambda q:gaps[min(len(gaps)-1,int(len(gaps)*q))]
        print('aside submits/s',round(rate,2),'gaps ms p50/p95/p99/max',*(round(p(q),3) for q in (.5,.95,.99,1)),flush=True)
        assert rate>.95*hz and p(.95)<1250/hz,(rate,hz,p(.95))
        print('PASS a hand on another screen',flush=True)
    # The menu of the desktop opens where it was asked for.
    for target in [desk,*every('AetherRoom')]:
        r=at(target)
        post(target,516,2,200+(200<<16))
        post(target,517,0,200+(200<<16))
        popup=wait(lambda:next(iter(every('AetherPortal')),None))
        time.sleep(.3)
        p=at(popup)
        print('Menu',p,'on',r,flush=True)
        assert r[0]-40<=p[0]<r[2] and r[1]-40<=p[1]<r[3]
        post(popup,0x100,27)
        wait(lambda:not every('AetherPortal'))
    print('PASS a menu on every screen',flush=True)
    cfg=Path(tmp)/'AetherSmoke/desktop-v1.json'
    profile=json.loads(cfg.read_text()) if cfg.exists() else {}
    for area,mark,first in [*all_[1:],all_[0]]:
        cfg.parent.mkdir(exist_ok=True)
        cfg.write_text(json.dumps({**profile,'home':0 if first else mark}))
        post(bar,0x8000+36,0)
        wait(settled(area))
        # Everything still answers there.
        post(bar,0x802a,18)
        popup=wait(lambda:next(iter(every('AetherPortal')),None))
        time.sleep(.4)
        p=at(popup)
        assert area[0]-40<=p[0]<area[2],(p,area)
        post(bar,0x802a,18)
        wait(lambda:not every('AetherPortal'))
        print('PASS the strip on',area,flush=True)
    # A number of a screen that is gone means the main one.
    cfg.write_text(json.dumps({**profile,'home':12345}))
    post(bar,0x8000+36,0)
    wait(settled(main))
    if profile:cfg.write_text(json.dumps(profile))
    else:cfg.unlink()
    print('PASS a screen that is gone',flush=True)
with tempfile.TemporaryDirectory() as tmp:
    home=make_home(tmp)
    flags=[flag for flag in sys.argv if flag in ('--static-desktop','--vapor-nvidia','--vapor-intel')]
    if '--snip' in sys.argv:flags.append('--snip-fixture')
    cycle='--cycle-test' in sys.argv
    short=rooms or '--cadence-only' in sys.argv or cycle or graphics or '--shot' in sys.argv or '--spam' in sys.argv or '--game' in sys.argv or '--blow' in sys.argv or '--files' in sys.argv or '--light' in sys.argv or '--reach' in sys.argv or '--keep' in sys.argv or '--snip' in sys.argv or '--spaces' in sys.argv or '--weave' in sys.argv or '--open' in sys.argv or '--suite' in sys.argv
    eco='--eco-profile' in sys.argv
    finish=next((n for n in [1,2] if '--finish-'+str(n) in sys.argv),0)
    if finish:
        cfg=Path(tmp)/'AetherSmoke/desktop-v1.json'
        cfg.parent.mkdir()
        cfg.write_text(json.dumps(dict(preset=0,dock_style=finish)))
    if eco:
        cfg=Path(tmp)/'AetherSmoke/desktop-v1.json'
        cfg.parent.mkdir()
        cfg.write_text('{"preset":1,"motion":2,"widgets":false,"magnify":false,"compact":true}')
    if '--enter' not in sys.argv:
        # Nobody is new here, so no panel opens by itself.
        mark=Path(tmp)/'AetherSmoke/hello-v1';mark.parent.mkdir(exist_ok=True);mark.touch()
        # The same words on every PC.
        mark.with_name('language.txt').write_text('vi')
    if '--enter' in sys.argv:
        from login_lane import play
        u.DestroyWindow(stub)
        play(u,exe,tmp,home,wait);print('PASS',flush=True);sys.exit(0)
    for mode in (['crash','host','hang'] if '--endings' in sys.argv else ['exit'] if flags or eco or short or resident else ['exit','crash','host','hang']):
        if '--one-screen' in sys.argv:
            only=Path(tmp)/'AetherSmoke/desktop-v1.json'
            only.parent.mkdir(exist_ok=True)
            only.write_text('{"rooms":false}')
        app=subprocess.Popen([exe,'--replace',*flags],cwd=tmp,env={**os.environ,'LOCALAPPDATA':tmp,'USERPROFILE':home,'AETHER_REPLAY_POINTER':'1','AETHER_NAMES_AT':str(Path('out/keeptest').resolve()),**({'AETHER_WEIGH_AFTER':'2'} if '--game' in sys.argv else {}),**({'AETHER_HIDDEN_AFTER':'2'} if '--blow' in sys.argv else {}),**({'AETHER_FILES_AT':str(Path('out/filetest').resolve())} if '--files' in sys.argv else {})})
        host=psutil.Process(app.pid)
        child=None
        try:
            h=wait(lambda:u.FindWindowW("AetherShellHost",None))
            desk=wait(lambda:u.FindWindowW("AetherDesktop",None))
            wait(lambda:not u.IsWindowVisible(stub))
            child=next(p for p in host.children() if Path(p.exe()).samefile(exe.with_name('Aether Bar.exe')))
            assert '--shell' in child.cmdline()
            wait(lambda:u.IsWindowVisible(desk))
            u.GetPropW.argtypes=[w.HWND,w.LPCWSTR]
            u.GetPropW.restype=c.c_size_t
            def frames():return u.GetPropW(desk,'Aether.Vapor.Frames')
            hz=u.GetPropW(desk,"Aether.Refresh.MilliHz")/1000
            print("Monitor Hz",hz,flush=True)
            assert baseline or 20<=hz<=1000
            f=frames()
            time.sleep(.9)
            print("DComp frames",f,frames(),flush=True)
            print(mode,"USS MiB",round(sum(p.memory_full_info().uss for p in (host,child))/2**20,2),"WS MiB",round((host.memory_info().rss+child.memory_info().rss)/2**20,2),flush=True)
            if '--regions' in sys.argv and mode=='exit':
                sys.path.insert(0,str(Path(__file__).parent));import regions
                regions.show(child.pid)
            if mode=='exit':
                bar=wait(lambda:u.FindWindowW("AetherBar",None))
                wait(lambda:u.GetPropW(bar,"Aether.AltTab"))
                if '--static-desktop' not in flags:assert frames()>f
                peak=sum(p.memory_info().rss for p in (host,child))
                max_private=sum(p.memory_full_info().uss for p in (host,child))
                def post(h,m,w,l=0):assert u.PostMessageW(h,m,w,l)
                def portal(name):
                    # One that leaves is hidden already, while its smoke is still there.
                    def find():
                        win=None
                        while win:=u.FindWindowExW(None,win,"AetherPortal","Aether "+name):
                            if u.IsWindowVisible(win):return win
                    return wait(find)
                def closed():
                    wait(lambda:not u.FindWindowW("AetherPortal",None))
                u.GetClientRect.argtypes=[w.HWND,c.POINTER(w.RECT)]
                size=w.RECT()
                assert u.GetClientRect(desk,c.byref(size))
                scale=u.GetPropW(desk,'Aether.Desktop.ScaleMilli')/1000
                assert scale>0
                print('Viewport',size.right,size.bottom,'scale',scale,flush=True)
                def click(win,x,y):
                    pos=int(x)+(int(y)<<16)
                    post(win,513,1,pos)
                    post(win,514,0,pos)
                def strip(style=0):
                    # Middles of the logo, the state of the machine and today,
                    # from the same sums as Scene::layout.
                    count=u.GetPropW(desk,"Aether.Desktop.TaskCount")
                    wide=round(size.right/scale)
                    pitch=35 if eco else 46 if style==1 else 41
                    span=(8+count)*pitch+(20 if count else 0)
                    start=(wide-span)//2
                    # One gap everywhere, and both sides mirror each other.
                    left,right=start-20,start+span+20
                    outer=min(wide-right-140-24,150)
                    y=size.bottom-30*scale
                    return dict(Start=((start+pitch/2)*scale,y),Tray=((right+70)*scale,y),
                                Today=((right+152+outer/2)*scale,y),
                                Usage=((left-70)*scale,y),
                                Vitals=((left-152-outer/2)*scale,y),
                                Files=((start+pitch*1.5)*scale,y))
                def board(popup,x,y,wide=368):
                    # A place on a panel. Those of smoke keep room for loose vapour.
                    rc=w.RECT()
                    assert u.GetClientRect(popup,c.byref(rc))
                    m=round(30*scale) if frames() else 0
                    one=(rc.right-2*m)/wide
                    return m+x*one,m+y*one
                def cloud(popup):
                    # What one sees of a panel has a window of its own, with more room.
                    win=None
                    while win:=u.FindWindowExW(None,win,"AetherCloud",None):
                        if u.IsWindowVisible(win):return win,round(114*scale)
                    return popup,round(30*scale)
                def track(label):
                    if resident:
                        from resident import measure
                        measure(label,host,child)
                        from regions import show
                        print('Pages',label,flush=True)
                        show(child.pid)
                track("start")
                if rooms:
                    many_screens(tmp,desk,bar,post,child.is_running)
                elif '--shot' in sys.argv:
                    from window_shot import save,stack
                    folder=Path(os.environ['AETHER_RESULTS'])
                    time.sleep(2.4)
                    save(desk,folder/'live-desktop.png')
                    for i in range(140):
                        t=i/140
                        post(desk,512,0,int(size.right*(.36+.36*t))+(int(size.bottom*(.6-.2*math.sin(t*5)))<<16))
                        time.sleep(.008)
                    save(desk,folder/'live-wake.png')
                    for title in ('Start','Tray','Usage','Today'):
                        click(desk,*strip()[title])
                        popup=portal(title)
                        time.sleep(.9)
                        view=cloud(popup)
                        stack([(desk,None),view],folder/f'live-{title.lower()}.png')
                        post(popup,0x100,27)
                        if title=='Tray':
                            began=time.monotonic()
                            for i in range(9):
                                if not u.IsWindowVisible(view[0]):break
                                save(view[0],folder/f'leave-{i}.png')
                                print('leave',i,round(time.monotonic()-began,3),flush=True)
                        closed()
                        time.sleep(.5)
                    for code,title in [(1,'search'),(10,'mixer'),(2,'windows')]:
                        post(h,0x8000+62,code)
                        mist=wait(lambda:u.FindWindowW("AetherMist",None))
                        time.sleep(1.1)
                        stack([(desk,None),cloud(mist),(bar,None)],folder/f'live-{title}.png')
                        post(bar,0x100,27)
                        wait(lambda:not u.FindWindowW("AetherMist",None))
                    print('PASS smoke behind the Bar comes and goes',flush=True)
                if '--spam' in sys.argv:
                    # Somebody who does everything too fast, over and over: opens and
                    # shuts panels, runs along the dock and up and down the rows.
                    from window_shot import grab,stack
                    import random
                    dice=random.Random(5)
                    folder=Path(os.environ['AETHER_RESULTS'])
                    u.GetPropW.restype=c.c_size_t
                    def windows(kind):
                        win=None
                        while win:=u.FindWindowExW(None,win,kind,None):
                            if u.IsWindowVisible(win):yield win
                    places=strip()
                    def sweep(target,y,seconds,wide=.30):
                        # A thread of its own starts without it, and points elsewhere.
                        u.SetThreadDpiAwarenessContext(c.c_void_p(-4))
                        began=time.perf_counter()
                        while (t:=time.perf_counter()-began)<seconds:
                            x=size.right*(.5+wide*math.sin(t*11+dice.random()*.2))
                            post(desk,512,0,int(x)+(int(y)<<16))
                            time.sleep(.004)
                    def rows(popup,seconds):
                        rc=w.RECT()
                        u.GetClientRect(popup,c.byref(rc))
                        began=time.perf_counter()
                        while (t:=time.perf_counter()-began)<seconds and u.IsWindow(popup):
                            x=rc.right*(.5+.3*math.sin(t*5));y=rc.bottom*(.5+.38*math.sin(t*13))
                            u.PostMessageW(popup,512,0,int(x)+(int(y)<<16))
                            time.sleep(.004)
                    u.IsWindow.argtypes=[w.HWND]
                    def resting():
                        time.sleep(3.2)
                        return child.memory_full_info().uss/2**20,child.num_handles()
                    most=0;opened=0
                    quick='--quick' in sys.argv
                    before=now=(0,0);late=[0]
                    turns=next((int(a[9:]) for a in sys.argv if a.startswith('--rounds=')),1 if quick else 3)
                    for turn in range(turns):
                        ticks=[];previous=frames()
                        for i in range(48):
                            name=dice.choice(list(places)) if i%6 else 'Tray'
                            # The same one many times in a row, then any other.
                            if i%12<7:name='Start' if turn%2 else 'Today'
                            click(desk,*places[name])
                            opened+=1
                            until=time.perf_counter()+dice.choice([.03,.06,.09,.14,.22])
                            while time.perf_counter()<until:
                                n=frames()
                                if n>previous:
                                    ticks.append((n,u.GetPropW(desk,'Aether.Vapor.CommitUs')));previous=n
                                time.sleep(.001)
                            assert child.is_running() and host.is_running()
                            assert len(list(windows('AetherPortal')))<=1,'one panel at a time'
                            most=max(most,len(list(windows('AetherCloud'))))
                            if turn==0 and not quick and i in (9,10,11,30):
                                seen=[(v,None) for v in windows('AetherCloud')]
                                stack([(desk,None),*seen],folder/f'spam-{i}.png')
                            if i%8==7:sweep(desk,size.bottom-30*scale,.35)
                            if i%16==15:
                                for popup in list(windows('AetherPortal')):rows(popup,.5)
                        late+=[(b-a)/1000 for (m,a),(n,b) in zip(ticks,ticks[1:]) if n==m+1]
                        for popup in list(windows('AetherPortal')):post(popup,0x100,27)
                        closed()
                        now=resting()
                        print('round',turn,'USS',round(now[0],1),'MiB handles',now[1],flush=True)
                        # What Windows loads once may come in the first round or in the second.
                        if turn<2:before=now
                    late.sort()
                    print('spam opened',opened,'clouds at once',most,'gaps ms p50/p95/p99/max',*[round(late[min(int(p*len(late)),len(late)-1)],2) for p in (.5,.95,.99,1)],flush=True)
                    assert most<=7 and now[0]-before[0]<8 and now[1]-before[1]<40,(before,now)
                    # A name runs along the dock with the hand. Look at it on the way.
                    for i in range(6):
                        import threading
                        running=threading.Thread(target=sweep,args=(desk,size.bottom-30*scale,.8,.1))
                        running.start()
                        a=u.GetPropW(desk,'Aether.Dock.Frames')
                        time.sleep(.21+.05*i)
                        print('dock frames',u.GetPropW(desk,'Aether.Dock.Frames')-a,flush=True)
                        image=grab(desk)[0]
                        running.join()
                        image.convert('RGB').crop((0,int(size.bottom-190*scale),size.right,size.bottom)).save(folder/f'name-{i}.png')
                    # Rows of the panel with the most of them.
                    click(desk,*places['Today'])
                    popup=portal('Today')
                    time.sleep(.8)
                    for i in range(4):
                        rows(popup,.23+.06*i)
                        stack([(desk,None),cloud(popup)],folder/f'row-{i}.png')
                    post(popup,0x100,27)
                    closed()
                    post(desk,0x02a3,0)
                    print('PASS panels, names and rows under a hasty hand',flush=True)
                    if quick:
                        post(h,0x312,20)
                        wait(lambda:u.IsWindowVisible(stub))
                        wait(lambda:app.poll() is not None and not child.is_running())
                        continue
                if '--files' in sys.argv:
                    from files_lane import play
                    play(u,desk,bar,child,post,portal,wait,click,board,closed,cloud)
                    from words_lane import play
                    play(desk,bar,child,post,portal,wait,click,board,closed,cloud,Path(tmp)/'AetherSmoke/language.txt')
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--reach' in sys.argv:
                    from reach_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed,size,Path(tmp)/'AetherSmoke/desktop-v1.json',cloud)
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--keep' in sys.argv:
                    from keep_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed,cloud,Path(tmp),str(exe.with_name('Aether Bar.exe')))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--open' in sys.argv:
                    from open_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed)
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--suite' in sys.argv:
                    from suite_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed,exe,Path(tmp))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--weave' in sys.argv:
                    from weave_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed,Path(tmp))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--spaces' in sys.argv:
                    from spaces_lane import play
                    play(u,desk,bar,child,post,portal,wait,closed,Path(tmp))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--snip' in sys.argv:
                    from snip_lane import play
                    play(u,bar,child,post,portal,wait,closed,Path(tmp))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--light' in sys.argv:
                    from light_lane import play
                    play(u,desk,size,scale,child,frames,post,wait,Path(tmp)/'AetherSmoke/desktop-v1.json',Path(os.environ['AETHER_RESULTS']))
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                if '--blow' in sys.argv:
                    from blow_lane import play
                    after,end=play(u,desk,bar,size,scale,child,post,portal,wait,click,board,closed)
                    try:
                        assert u.PostMessageW(h,0x312,20,0)
                        wait(lambda:u.IsWindowVisible(stub))
                        wait(lambda:app.poll() is not None and not child.is_running())
                        after()
                    finally:end()
                    continue
                if '--game' in sys.argv:
                    from game_lane import play
                    play(u,c,w,desk,bar,size,host,child,frames,post,portal,wait)
                    from game_lane import ledger
                    ledger(Path(tmp),post,portal,wait,bar,click,board,closed,child)
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    print('PASS restored after games',flush=True)
                    continue
                if graphics:
                    from graphics_counter import sample
                    sample(desk,size,scale,host,child,frames,post)
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                u.IsWindow.argtypes=[w.HWND]
                if not flags and not eco and not resident and not rooms:
                    for title,at in strip(finish).items():
                        click(desk,*at)
                        try:popup=portal(title)
                        except TimeoutError:
                            # While something plays on this computer, the player stands there and opens its own page.
                            if title!='Vitals':raise
                            popup=portal('Today');print('Something plays: that pill is the player',flush=True)
                        post(popup,0x100,27)
                        closed()
                    print('PASS strip opens every panel',flush=True)
                    # Every page of the settings, without changing anything there.
                    click(desk,*strip(finish)['Tray'])
                    popup=portal('Tray')
                    for x,y in [(98,43),(270,43),(55,101),(141,101),(227,101),(334,360)]:
                        click(popup,*board(popup,x,y))
                        time.sleep(.5)
                        assert child.is_running() and u.IsWindow(popup)
                        post(popup,0x100,27)
                        time.sleep(.1)
                        assert u.FindWindowW("AetherPortal","Aether Tray"),'Esc on a page leads back, it does not close'
                    post(popup,0x100,27)
                    closed()
                    print('PASS pages of the settings and the way back',flush=True)
                    drop=lambda:u.FindWindowW("AetherIsland","Aether Island")
                    assert drop() and not u.IsWindowVisible(drop())
                    log=Path(home)/'.claude/projects/test/session.jsonl'
                    log.parent.mkdir(parents=True,exist_ok=True)
                    began=time.monotonic()
                    log.write_text(json.dumps(dict(type='assistant',isSidechain=False,cwd='C:/work/Smoke',
                        message=dict(stop_reason='end_turn',content=[dict(type='text',text='private')])))+'\n')
                    wait(lambda:u.IsWindowVisible(drop()),25)
                    print('PASS the drop says that Claude is done after',round(time.monotonic()-began,1),'s',flush=True)
                    if '--drop-shot' in sys.argv:
                        from window_shot import stack
                        time.sleep(.6)
                        stack([(desk,None),(cloud(drop())[0],None)],Path(os.environ['AETHER_RESULTS'])/'drop.png')
                    wait(lambda:not u.IsWindowVisible(drop()),12)
                    print('PASS the drop dissolves by itself',flush=True)
                    kept=Path(tmp)/'AetherSmoke/usage-v1.json'
                    wait(kept.exists)
                    raw=kept.read_text()
                    assert 'id-0' in raw and 'nobody' not in raw and 'token' not in raw,raw
                    print('PASS limits of AI tools read, no name or key kept',flush=True)
                    prefs=Path(tmp)/'AetherSmoke/desktop-v1.json'
                    click(desk,*strip(finish)['Tray'])
                    popup=portal('Tray')
                    # Versions before 1.4 had four scenes in this row.
                    first,step,all_=(55,86,(1,2,3,0)) if baseline else (46,69,(1,2,3,4,0))
                    for key in all_:
                        click(popup,*board(popup,first+step*key,251))
                        wait(lambda:prefs.exists() and json.loads(prefs.read_text())['preset']==key)
                    post(popup,0x100,27)
                    closed()
                    assert json.loads(prefs.read_text())["dock_style"]==finish
                    print("PASS profile roundtrip, live clicks, style",finish,flush=True)
                    if '--test-dock-only' in sys.argv:
                        for expected in [True,False]:
                            post(desk,0x100,0x76)
                            wait(lambda:json.loads(prefs.read_text()).get('dock_only',False)==expected)
                            post(desk,0x100,0x76,1<<30)
                            click(desk,*strip(finish)["Tray"])
                            if expected:
                                time.sleep(.2)
                                assert not u.FindWindowW("AetherPortal",None)
                            else:
                                popup=portal("Tray")
                                post(popup,0x100,27)
                                closed()
                        print("PASS F7, auto-repeat, hidden target and redisplay",flush=True)
                        handles=[]
                        for expected in [1,2,0]*3:
                            prev=u.GetPropW(desk,"Aether.Dock.Frames")
                            post(desk,0x100,0x77)
                            wait(lambda:json.loads(prefs.read_text()).get("dock_style")==expected)
                            wait(lambda:u.GetPropW(desk,"Aether.Dock.Frames")>prev)
                            assert u.GetPropW(desk,"Aether.Dock.Visuals")>=9
                            post(desk,0x100,0x77,1<<30)
                            time.sleep(.07)
                            assert json.loads(prefs.read_text())["dock_style"]==expected
                            click(desk,*strip(expected)["Start"])
                            post(portal("Start"),0x100,27)
                            closed()
                            handles.append(child.num_handles())
                        print("PASS F8, 9 changes, held key, live visuals, Start after switching",handles,flush=True)
                        assert max(handles[3:])-min(handles[3:])<32,handles
                        # An icon is carried to another place, and once the hand thinks better of it.
                        kept=Path(tmp)/'AetherSmoke/shelf-v1.bin'
                        from window_shot import save
                        begin=strip(json.loads(prefs.read_text())['dock_style'])
                        pitch=(begin['Files'][0]-begin['Start'][0])
                        seat=lambda i:begin['Start'][0]+pitch*(2+i)
                        def carry(a,b,cancel=False):
                            y=int(begin['Start'][1])<<16
                            post(desk,512,0,int(seat(a))+y)
                            post(desk,513,1,int(seat(a))+y)
                            for i in range(1,13):
                                post(desk,512,1,int(seat(a)+(seat(b)-seat(a))*i/12)+y)
                                time.sleep(.012)
                            if cancel:
                                post(desk,0x100,27)
                                time.sleep(.1)
                            post(desk,514,0,int(seat(b))+y)
                        carry(0,2,True)
                        time.sleep(.4)
                        assert not kept.exists() and host.is_running() and child.is_running()
                        seen=[]
                        for a,b in [(0,2),(4,0),(2,1)]:
                            carry(a,b)
                            wait(lambda:kept.exists() and kept.read_bytes() not in seen)
                            seen.append(kept.read_bytes())
                        assert u.GetPropW(desk,"Aether.Dock.Visuals")>=9
                        time.sleep(.5)
                        post(desk,0x02a3,0)
                        save(desk,Path(os.environ['AETHER_RESULTS'])/'dock-order.png')
                        print("PASS icons carried to other places, Esc puts one back, order kept in",kept.name,flush=True)
                if '--static-desktop' not in flags and not resident and not rooms:
                    import math
                    def run_motion(lane, duration):
                        global peak,max_private
                        stamp=time.perf_counter()
                        memory_at=stamp
                        sample0=frames()
                        lens=lambda:u.GetPropW(desk,"Aether.Dock.Frames")
                        first_lens=prior_lens=lens()
                        changes=[]
                        ticks=[]
                        previous=sample0
                        last=stamp
                        cpu=lambda:sum(sum(p.cpu_times()[:2]) for p in [host,child])
                        begin=cpu()
                        turns=0
                        marks=[]
                        while time.perf_counter()-stamp<duration:
                            now=time.perf_counter()
                            dt=now-stamp
                            if now>=memory_at:
                                peak=max(peak,sum(p.memory_info().rss for p in (host,child)))
                                memory_at=now+.1
                            if lane=="open":
                                # The largest panel comes and goes, and nothing else moves.
                                if dt>turns*.8+.1:
                                    if turns%2:post(portal('Start'),0x100,27)
                                    else:click(desk,*strip(finish)['Start'])
                                    marks.append(u.GetPropW(desk,'Aether.Vapor.CommitUs'))
                                    turns+=1
                            elif now-last>.003:
                                x=size.right*.5+170*scale*math.sin(dt*7)
                                y=size.bottom*.52 if lane=="smoke" else size.bottom-30*scale
                                if lane=="stir":
                                    # Fast circles wind the smoke up, which costs the most.
                                    x=size.right*(.58+.17*math.cos(dt*9.6))
                                    y=size.bottom*(.50+.25*math.sin(dt*9.6))
                                post(desk,512,0,int(x)+(int(y)<<16))
                                last=now
                            n=frames()
                            if n>previous:
                                us=u.GetPropW(desk,"Aether.Vapor.CommitUs")
                                if frames()==n:
                                    ticks.append((n,us))
                                    previous=n
                            if lane=="dock":
                                seq=lens()
                                if seq>prior_lens:
                                    stamp_us=u.GetPropW(desk,"Aether.Dock.CommitUs")
                                    if lens()==seq:
                                        changes.append((seq,stamp_us))
                                        prior_lens=seq
                            time.sleep(.001)
                        elapsed=time.perf_counter()-stamp
                        max_private=max(max_private,sum(p.memory_full_info().uss for p in (host,child)))
                        assert len(ticks)>5
                        speed=(previous-sample0)/elapsed
                        if eco and lane!='open': assert speed<40
                        gaps=sorted((y-x)/1000 for (m,x),(n,y) in zip(ticks,ticks[1:]) if n==m+1)
                        results=Path(os.environ['AETHER_RESULTS'])
                        (results/(lane+'.csv')).write_text('commit,us\n'+''.join(f'{i},{us}\n' for i,us in ticks))
                        if marks:(results/'marks.csv').write_text('us\n'+''.join(f'{us}\n' for us in marks))
                        if lane=="dock":
                            (results/'lens.csv').write_text('commit,us\n'+''.join(f'{i},{us}\n' for i,us in changes))
                            print("Icon transforms/s",round((prior_lens-first_lens)/elapsed,2),"retained visuals",u.GetPropW(desk,"Aether.Dock.Visuals"),flush=True)
                            assert u.GetPropW(desk,"Aether.Dock.Visuals")>=9
                            assert len(changes)>10
                        print(lane,"cumulative sampled WS peak",round(peak/2**20,2),"MiB","submits/s",round(speed,2),"gaps ms p50/p95/p99/max",*[round(gaps[min(int(p*len(gaps)),len(gaps)-1)],3) for p in (.5,.95,.99,1)],
                              "intervals",len(gaps),"of",previous-sample0-1,"cpu %",round(100*(cpu()-begin)/(elapsed*psutil.cpu_count()),3),flush=True)
                    for lane in ('smoke','stir','dock'):
                        run_motion(lane,next((float(a[10:]) for a in sys.argv if a.startswith('--seconds=')),30 if '--stress' in sys.argv else 3))
                    run_motion('open',6.4)
                    closed()
                    print("PASS raw gesture intervals recorded",flush=True)
                    post(desk,0x02a3,0)
                    time.sleep(1.5)
                    f0=frames()
                    time.sleep(1)
                    print("Idle submits in 1s",frames()-f0,flush=True)
                if not flags and not eco and not resident and not rooms:
                    post(bar,0x7e,32,size.right+(size.bottom<<16))
                    time.sleep(.1)
                    assert u.GetPropW(desk,"Aether.Refresh.MilliHz")==int(hz*1000)
                    cycles=[]
                    for motion in [2,0,1]*(10 if cycle else 1):
                        post(desk,0x100,0x75)
                        wait(lambda:json.loads(prefs.read_text())["motion"]==motion)
                        if motion==0:
                            wait(lambda:frames()==0)
                            if cycle:time.sleep(.5)
                        else:
                            wait(lambda:frames()>0)
                            post(desk,512,0,300+(300<<16))
                            # A panel that still comes or goes has a pace of its own.
                            for attempt in range(6):
                                time.sleep(.2)
                                before=frames()
                                time.sleep(.55)
                                speed=(frames()-before)/.55
                                if (speed<40)==(motion==2):break
                            print('F6 motion',motion,'submits/s',round(speed,1),flush=True)
                            assert (0<speed<40 if motion==2 else speed>40)
                        if cycle:
                            if motion==1:cycles.append((child.memory_full_info().uss/2**20,child.num_handles()))
                            print("motion",motion,"WS",round(sum(p.memory_info().rss for p in (host,child))/2**20,2),"USS",round(sum(p.memory_full_info().uss for p in (host,child))/2**20,2),"handles",child.num_handles(),flush=True)
                    if cycle:
                        assert cycles[-1][0]-cycles[1][0]<6 and cycles[-1][1]-cycles[1][1]<16,cycles
                        print("PASS bounded residency and handles",cycles[1],cycles[-1],flush=True)
                    print("PASS display message and live GPU/Eco/Static/GPU",flush=True)
                if short:
                    assert u.PostMessageW(h,0x312,20,0)
                    wait(lambda:u.IsWindowVisible(stub))
                    wait(lambda:app.poll() is not None and not child.is_running())
                    continue
                for cmd,title in [(17,"Start"),(18,"Tray"),(20,"Today"),(19,"Switch")]:
                    # Today is not one of the supervisor's own shortcuts.
                    post(*((bar,0x802a) if cmd==20 else (h,0x803e)),cmd)
                    hwnd=portal(title)
                    if cmd==17:
                        post(hwnd,0x102,ord("A"))
                        post(hwnd,0x100,8)
                        post(hwnd,0x100,34)
                    if cmd==18:
                        # Preview the drag and cancel via Escape. Never issue a volume release.
                        for x in [150,220,300]:
                            a,b=board(hwnd,x,151)
                            pos=int(a)+(int(b)<<16)
                            post(hwnd,513 if x==150 else 512,1,pos)
                    time.sleep(.55)
                    peak=max(peak,host.memory_info().rss+child.memory_info().rss)
                    max_private=max(max_private,sum(p.memory_full_info().uss for p in (host,child)))
                    track(title)
                    print('PASS panel',title,'WS',round((host.memory_info().rss+child.memory_info().rss)/2**20,2),'MiB',flush=True)
                    post(hwnd,0x100,27)
                    closed()
                if not flags and not eco:
                    post(h,0x312,27)
                    post(portal("Start"),0x100,27)
                    closed()
                    print('PASS supervisor shortcut routing',flush=True)
                fixture=u.CreateWindowExW(0,"STATIC","Aether Switch fixture",0x10cf0000,150,150,330,240,None,None,None,None)
                assert fixture
                u.IsIconic.argtypes=[w.HWND]
                try:
                    u.ShowWindow(fixture,6)
                    wait(lambda:u.IsIconic(fixture))
                    post(bar,0x802a,30)
                    portal("Switch")
                    post(bar,0x802a,31)
                    post(bar,0x802a,33)
                    closed()
                    assert u.IsIconic(fixture)
                    post(bar,0x802a,30)
                    portal("Switch")
                    post(bar,0x802a,32)
                    closed()
                    wait(lambda:not u.IsIconic(fixture))
                    print("PASS Alt cycle cancel, reverse and restore",flush=True)
                    extra=u.CreateWindowExW(0,"STATIC","Second Aether Switch fixture",0x10cf0000,180,190,330,240,None,None,None,None)
                    assert extra
                    try:
                        if '--drop-shot' in sys.argv:
                            from window_shot import stack
                            post(bar,0x802a,30)
                            popup=portal("Switch")
                            time.sleep(.7)
                            veil=wait(lambda:u.FindWindowW("AetherMist",None))
                            stack([(desk,None),cloud(veil),(popup,None)],Path(os.environ['AETHER_RESULTS'])/'switch.png')
                            post(bar,0x802a,33)
                            closed()
                            wait(lambda:not u.FindWindowW("AetherMist",None))
                            print('PASS smoke behind the switcher comes and goes',flush=True)
                            post(h,0x8000+62,13)
                            popup=portal('Files')
                            time.sleep(.9)
                            assert child.is_running()
                            post(popup,0x100,27)
                            closed()
                            print('PASS files open as a panel',flush=True)
                        u.ShowWindow(fixture,6)
                        u.ShowWindow(extra,6)
                        wait(lambda:u.IsIconic(fixture) and u.IsIconic(extra))
                        post(bar,0x802a,30)
                        portal("Switch")
                        post(bar,0x802a,30)
                        post(bar,0x802a,31)
                        post(bar,0x802a,32)
                        closed()
                        wait(lambda:bool(u.IsIconic(fixture))!=bool(u.IsIconic(extra)))
                        print("PASS two windows, restored exactly one",flush=True)
                    finally:u.DestroyWindow(extra)
                finally:u.DestroyWindow(fixture)
                if not flags and not eco:
                    post(h,0x803e,18)
                    popup=portal('Tray')
                    click(popup,*board(popup,250,360))
                    closed()
                    wait(lambda:u.IsWindowVisible(stub))
                    post(desk,0x113,6)
                    wait(lambda:not u.IsWindowVisible(stub))
                    print("PASS Windows tray reveal and return",flush=True)
                for code in [1,2,4,5,6,10,14,16]:
                    assert u.PostMessageW(h,0x8000+62,code,0)
                    before=time.monotonic()
                    def sample():
                        global peak,max_private
                        peak=max(peak,host.memory_info().rss+child.memory_info().rss)
                        max_private=max(max_private,sum(p.memory_full_info().uss for p in (host,child)))
                        return time.monotonic()-before>.35
                    wait(sample)
                    track(str(code))
                    assert child.is_running() and not u.IsWindowVisible(stub)
                print("Replacement sampled peak MiB",round(peak/2**20,2),"USS",round(max_private/2**20,2),flush=True)
                cpu=lambda:sum(sum(p.cpu_times()[:2]) for p in [host,child])
                t=cpu()
                time.sleep(3)
                print("Idle CPU percent of machine, 3 s",round(100*(cpu()-t)/(3*psutil.cpu_count()),3),flush=True)
                time.sleep(1.5)
                track('rest')
                if '--regions' in sys.argv:regions.show(child.pid)
                print("Resting USS MiB",round(sum(p.memory_full_info().uss for p in (host,child))/2**20,2),"WS MiB",round(sum(p.memory_info().rss for p in (host,child))/2**20,2),flush=True)
            start=time.monotonic()
            if mode=='exit':
                if flags or eco or resident or finish:assert u.PostMessageW(h,0x312,20,0)
                else:
                    # The way out that is written on the panel.
                    post(h,0x803e,18)
                    popup=portal('Tray')
                    click(popup,*board(popup,334,360))
                    time.sleep(.5)
                    # The last tile, back to Windows. The others ask twice.
                    click(popup,*board(popup,270,321))
            if mode=='crash':child.kill()
            if mode=='host':host.kill()
            if mode=='hang':child.suspend()
            wait(lambda:u.IsWindowVisible(stub))
            wait(lambda:app.poll() is not None and not child.is_running())
            assert not u.FindWindowW('AetherDesktop',None)
            print('PASS restored',mode,round(time.monotonic()-start,2),'s',flush=True)
        finally:
            if app.poll() is None:app.kill()
            app.wait()
            if child and child.is_running():
                try:
                    child.kill()
                    child.wait(timeout=5)
                except psutil.NoSuchProcess:pass
u.DestroyWindow(stub)
