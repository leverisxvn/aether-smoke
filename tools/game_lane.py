"""A window that fills the screen comes and goes, as a game does. Part of replacement-test."""
import subprocess,time,psutil

def make(u,c,w,name):
    # A plain control lets the pointer through, which no program does.
    from __main__ import WndClass,wc
    kind=WndClass(proc=wc.proc,inst=wc.inst,cls=name);assert u.RegisterClassW(c.byref(kind))
def play(u,c,w,desk,bar,size,host,child,frames,post,portal,wait):
    u.SetPropW.argtypes=[w.HWND,w.LPCWSTR,w.HANDLE]
    u.RemovePropW.argtypes=[w.HWND,w.LPCWSTR]
    u.GetWindowRect.argtypes=[w.HWND,c.POINTER(w.RECT)]
    at=w.RECT();assert u.GetWindowRect(desk,c.byref(at))
    make(u,c,w,'TestProgram')
    asleep=lambda:bool(u.GetPropW(desk,'Aether.Desktop.Asleep'))
    uss=lambda p:p.memory_full_info().uss/2**20
    def show(label):
        # What the graphics chip holds for it, which no list of tasks shows. The
        # memory of an Intel chip is the same as ours.
        lines=subprocess.run(['typeperf','-sc','1',*[f'\\GPU Process Memory(pid_{child.pid}_*)\\{n} Usage' for n in ('Shared','Dedicated')]],capture_output=True,text=True,errors='replace').stdout.splitlines()
        rows=[l.split('","') for l in lines if l.startswith('"')]
        held={n:sum(float(v.strip('" ')) for h,v in zip(*rows[:2]) if n+' Usage' in h and v.strip('" ')) for n in ('Shared','Dedicated')} if len(rows)>1 else {}
        print(f'{label:<22} USS shell {uss(host):5.1f} smoke {uss(child):5.1f} MiB, handles {child.num_handles()}, graphics',{n:round(v/2**20,1) for n,v in held.items()},flush=True)
    def enter():
        game=u.CreateWindowExW(0,'TestProgram','Game',0x90000000,at.left,at.top,at.right-at.left,at.bottom-at.top,None,None,None,None)
        assert game and u.SetPropW(desk,'Aether.Test.Front',game)
        return game
    def leave(game):
        u.RemovePropW(desk,'Aether.Test.Front');u.DestroyWindow(game)
    def awake():return not asleep() and frames()>3
    # A large window with a caption, as most programs have one, over everything.
    import regions
    time.sleep(1);show('before');regions.show(child.pid)
    if '--brief' in __import__('sys').argv:return
    u.SetPropW(desk,'Aether.Test.Front',None)
    big=u.CreateWindowExW(0,'TestProgram','Work',0x90CA0000,at.left-8,at.top-32,at.right-at.left+16,at.bottom-at.top+40,None,None,None,None)
    time.sleep(6.5);show('under a window');assert not asleep()
    retired=lambda:bool(u.GetPropW(desk,'Aether.Vapor.Retired'));assert retired(),'the picture is given back'
    regions.show(child.pid)
    other=u.FindWindowW('AetherRoom',None);print('other screen',other,'given back',bool(other and u.GetPropW(other,'Aether.Vapor.Retired')),flush=True)
    gaps=[]
    for i in range(3):
        if not big:big=u.CreateWindowExW(0,'TestProgram','Work',0x90CA0000,at.left-8,at.top-32,at.right-at.left+16,at.bottom-at.top+40,None,None,None,None)
        wait(retired);began=time.perf_counter()
        u.ShowWindow(big,6)
        while retired() and time.perf_counter()-began<3:time.sleep(.001)
        n=frames()
        while frames()==n and time.perf_counter()-began<3:time.sleep(.001)
        gaps.append(round(1000*(time.perf_counter()-began)))
        time.sleep(.3);u.DestroyWindow(big);big=None;time.sleep(.5)
    print('smoke is there after a window shrinks, ms',gaps,flush=True)
    time.sleep(1.2);show('window closed')
    began=time.perf_counter();game=enter()
    wait(asleep);print('asleep after',round(time.perf_counter()-began,2),'s',flush=True)
    time.sleep(.3);show('just asleep')
    time.sleep(3.2);show('in the game')
    cpu=lambda:sum(sum(p.cpu_times()[:2]) for p in (host,child))
    t=cpu();n=frames();time.sleep(6)
    print('in the game: CPU percent of machine',round(100*(cpu()-t)/6/psutil.cpu_count(),3),'pictures',frames()-n,flush=True)
    inside=uss(host)+uss(child)
    # What the user may do meanwhile: another minute, another size, a panel.
    post(desk,0x113,1);post(desk,0x7e,32,0);time.sleep(.6);assert asleep()
    began=time.perf_counter();leave(game);wait(awake)
    print('smoke again after',round(1000*(time.perf_counter()-began)),'ms',flush=True)
    time.sleep(2.4);show('after the game')
    game=enter();wait(asleep)
    began=time.perf_counter();post(bar,0x802a,18);popup=portal('Tray')
    print('a panel in the game after',round(1000*(time.perf_counter()-began)),'ms',flush=True)
    u.SetPropW(desk,'Aether.Test.Front',popup);time.sleep(.8);assert not asleep()
    post(popup,0x100,27);u.SetPropW(desk,'Aether.Test.Front',game)
    wait(asleep);print('PASS a panel wakes the smoke, and it goes back to sleep',flush=True)
    leave(game);wait(awake)
    # A short one is not worth it, and hasty changes do no harm.
    game=enter();time.sleep(1.2);assert not asleep();leave(game);time.sleep(.5);assert awake()
    print('PASS a short one changes nothing',flush=True)
    seen=[]
    for i in range(6):
        game=enter();wait(asleep);time.sleep(.1*i);leave(game);wait(awake);time.sleep(.15*i)
        seen.append((round(uss(child),1),child.num_handles()))
    time.sleep(4);show('after 8 games');print('each time',seen,flush=True)
    assert child.is_running()
    print('in the game',round(inside,1),'MiB, goal 15:','PASS' if inside<=15 else 'MISSED',flush=True)
def ledger(tmp,post,portal,wait,bar,click,board,closed,child):
    """The first weighing is written down once, and its page opens and closes."""
    import json
    file=tmp/'AetherSmoke/ledger-v1.json';wait(file.exists)
    all_=json.loads(file.read_text(encoding='utf8'));one=all_[-1]
    assert len(all_)==1 and one['processes']>10 and one['used']<one['total'] and one['apps'],one
    # Numbers only. The names of the programs stay on this machine.
    print('ledger',{k:one[k] for k in ('used','total','kernel','processes','after','cpu','gpu')},len(one['apps']),'programs',flush=True)
    post(bar,0x802a,23);popup=portal('Vitals');time.sleep(1.8)
    click(popup,*board(popup,324,68,440));time.sleep(.8);assert child.is_running()
    from __main__ import u
    post(popup,0x100,27);time.sleep(.5);assert u.IsWindowVisible(popup),'Esc leads back first'
    post(popup,0x100,27);closed()
    print('PASS the page of the memory opens and leads back',flush=True)
