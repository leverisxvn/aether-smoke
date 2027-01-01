"""Windows share the screen in smoke: dragged onto the strip, chosen, let go of, pulled. Part of replacement-test."""
import ctypes as c,ctypes.wintypes as w,json,os,random,shutil,subprocess,time,psutil
from pathlib import Path
from reach_lane import Reader

def play(u,desk,bar,child,post,portal,wait,closed,home):
    from window_shot import stack
    folder=Path(os.environ['AETHER_RESULTS']);r=Reader()
    root=Path('out/weavetest').resolve();assert root.name=='weavetest';root.mkdir(exist_ok=True)
    first=root/'Paper1.exe'
    subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe','/platform:x64','/codepage:65001',
        '/out:'+str(first),'/r:System.Windows.Forms.dll','/r:System.Drawing.dll',str(Path(__file__).with_name('Paper.cs'))],check=True)
    names=[f'Paper{n}' for n in (1,2,3,4,5)];exes=[root/(n+'.exe') for n in names]
    for e in exes[1:]:shutil.copy(first,e)
    def papers():return [p for p in psutil.process_iter(['exe']) if p.info['exe'] and Path(p.info['exe']) in exes]
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    u.NotifyWinEvent.argtypes=[w.DWORD,w.HWND,w.LONG,w.LONG]
    frame_=c.WinDLL('dwmapi').DwmGetWindowAttribute;frame_.argtypes=[w.HWND,w.DWORD,c.c_void_p,w.DWORD]
    find=lambda n:u.FindWindowW(None,n)
    def frame(n):
        a=w.RECT();assert frame_(find(n),9,c.byref(a),16)==0;return [a.left,a.top,a.right,a.bottom]
    def until(test,most=6):
        t=time.perf_counter()
        while not test():
            assert time.perf_counter()-t<most,{n:frame(n) for n in names if find(n)};time.sleep(.004)
        return time.perf_counter()-t
    def clouds():
        win=None;out=[]
        while win:=u.FindWindowExW(None,win,'AetherCloud',None):
            if u.IsWindowVisible(win):out.append(win)
        return out
    calm=lambda:until(lambda:not clouds())
    wide,high=u.GetSystemMetrics(0),u.GetSystemMetrics(1)
    work=w.RECT();u.SystemParametersInfoW(48,0,c.byref(work),0)
    def move(n,x,y):
        """The hand is in the middle of the title, so many pixels from the corner of the screen."""
        a=frame(n);b=w.RECT();u.GetWindowRect(find(n),c.byref(b))
        u.SetWindowPos(find(n),None,int(x-(a[2]-a[0])/2-(a[0]-b.left)),int(y-12-(a[1]-b.top)),0,0,0x15)
    def grip(n):
        u.SetWindowPos(find(n),0,0,0,0,0,0x13);u.NotifyWinEvent(0xA,find(n),0,0);time.sleep(.04)
    def drop(n):u.NotifyWinEvent(0xB,find(n),0,0)
    def glide(n,a,b,s=.25):
        t=time.perf_counter()
        while (k:=(time.perf_counter()-t)/s)<1:move(n,a[0]+(b[0]-a[0])*k,a[1]+(b[1]-a[1])*k);time.sleep(.008)
        move(n,*b)
    def shot(name,extra=()):stack([(desk,None),*[(h,None) for h in clouds()]],folder/(name+'.png'))
    def tidy(area,n,gap=6,most=40):
        """Nothing overlaps, and the windows fill the screen but for the gaps."""
        for i,a in enumerate(area):
            for b in area[i+1:]:assert a[2]<=b[0] or b[2]<=a[0] or a[3]<=b[1] or b[3]<=a[1],(a,b)
        full=sum((a[2]-a[0])*(a[3]-a[1]) for a in area)/((work.right-work.left)*(work.bottom-work.top))
        assert len(area)==n and full>.9,(full,area);return round(full,3)
    floor=high-8;x=lambda k:wide*(.14+.72*k);middle=(wide*.5,high*.4)
    assert not papers(),'an old paper still lies there'
    strip=lambda:[q['name'] for q in r.ask('list',desk)['parts']]
    offer=lambda:next((n for n in strip() if 'Hoàn tác' in n),None)
    try:
        for e in exes[:4]:subprocess.Popen([str(e)],cwd=root)
        until(lambda:all(find(n) and u.IsWindowVisible(find(n)) for n in names[:4]),12)
        for n,(a,b) in zip(names,[(.05,.06),(.3,.1),(.55,.05),(.2,.4)]):
            u.SetWindowPos(find(n),0,int(a*wide),int(b*high),int(.36*wide),int(.42*high),0x14)
        time.sleep(.5);old={n:frame(n) for n in names[:4]}
        # Only passing by the strip does nothing.
        grip('Paper1');glide('Paper1',middle,(x(.7),floor),.1);time.sleep(.05);glide('Paper1',(x(.7),floor),middle,.1);time.sleep(.3)
        assert not clouds();drop('Paper1');time.sleep(.2);assert not clouds() and all(frame(n)==old[n] for n in names[1:4])
        print('PASS passing by the strip does nothing',flush=True)
        # Onto the strip, along it, and up into a place.
        was=frame('Paper1');grip('Paper1');glide('Paper1',middle,(x(.2),floor));t=until(clouds);print('smoke after',round(1000*t),'ms',flush=True)
        for k,name in [(.25,'rise'),(.8,'settled')]:time.sleep(k if name=='rise' else .7);shot(name)
        glide('Paper1',(x(.2),floor),(x(.98),floor),.5);time.sleep(.5);shot('four')
        glide('Paper1',(x(.98),floor),(wide*.8,high*.3));time.sleep(.45);shot('chosen')
        t=time.perf_counter();drop('Paper1')
        until(lambda:all(frame(n)!=old[n] for n in names[1:4]) and frame('Paper1')[1]<60);moved=time.perf_counter()-t
        time.sleep(max(0,.3-(time.perf_counter()-t)));shot('melt');calm();gone=time.perf_counter()-t
        now=[frame(n) for n in names[:4]];full=tidy(now,4);a=now[0]
        assert a[0]<wide*.8<a[2] and a[1]<high*.3<a[3],('not where the hand was',a)
        print('PASS four windows share',full,'of the screen. Moved after',round(1000*moved),'ms, smoke gone after',round(1000*gone),'ms',flush=True)
        # A gap is pulled: the neighbours go along, all the time.
        left=min(names[:4],key=lambda n:(frame(n)[0]+frame(n)[1]));f=frame(left);h=find(left)
        b=w.RECT();u.GetWindowRect(h,c.byref(b));u.NotifyWinEvent(0xA,h,0,0);time.sleep(.06)
        for i in range(1,21):u.SetWindowPos(h,None,b.left,b.top,b.right-b.left+int(.10*wide*i/20),b.bottom-b.top,0x14);time.sleep(.016)
        time.sleep(.15);tidy([frame(n) for n in names[:4]],4);u.NotifyWinEvent(0xB,h,0,0);time.sleep(.5)
        wider=frame(left);assert abs(wider[2]-f[2]-.10*wide)<8,(f,wider);tidy([frame(n) for n in names[:4]],4)
        lines=json.loads((home/'AetherSmoke/plans-v1.json').read_text());print('PASS a pulled gap takes its neighbours along, and is remembered',lines,flush=True)
        # Everything back, step by step: the gap, then the places.
        post(bar,0x802a,35);p=portal('Desks');names_=lambda:[q['name'] for q in r.ask('list',p)['parts']]
        wait(lambda:'Hoàn tác' in names_());time.sleep(1.2);stack([(desk,None),(clouds()[0],None)],folder/'panel.png')
        r.ask('press',p,'Hoàn tác');until(lambda:frame(left)==f);r.ask('press',p,'Hoàn tác')
        until(lambda:all(frame(n)==old[n] for n in names[1:4]));until(lambda:frame('Paper1')==was)
        print('PASS two steps back and all is as it was',flush=True)
        # From the panel, without a hand: the ones in front. The strip offers to take it back.
        r.ask('press',p,'Chính và hai ô');closed();until(clouds);time.sleep(.45);shot('panel-smoke');calm();time.sleep(.2)
        front=[n for n in names[:4] if frame(n)!=old.get(n) and frame(n)!=was];tidy([frame(n) for n in front],3)
        print('PASS a layout from the panel',flush=True)
        name=offer();assert name,strip();shot('offer');r.ask('press',desk,name)
        until(lambda:all(frame(n)==old[n] for n in names[1:4]) and frame('Paper1')==was);time.sleep(1.2);assert not offer()
        print('PASS taken back on the strip',flush=True)
        # Escape, or a window that is put back: nothing has happened.
        now={n:frame(n) for n in names[:4]};grip('Paper2');glide('Paper2',middle,(x(.5),floor));until(clouds)
        time.sleep(.3);b=now['Paper2'];q=w.RECT();u.GetWindowRect(find('Paper2'),c.byref(q));a=frame('Paper2')
        u.SetWindowPos(find('Paper2'),None,b[0]-(a[0]-q.left),b[1]-(a[1]-q.top),0,0,0x15);drop('Paper2');calm()
        assert {n:frame(n) for n in names[:4]}==now;print('PASS taken back, nothing has happened',flush=True)
        # Only on its way to a screen beside or below: the smoke goes while the window is still held, and comes again.
        grip('Paper2');glide('Paper2',middle,(x(.5),floor));until(clouds);glide('Paper2',(x(.5),floor),(wide*1.3,floor),.15);calm()
        glide('Paper2',(wide*1.3,floor),(x(.5),floor),.1);until(clouds);glide('Paper2',(x(.5),floor),(wide*1.3,floor),.1);calm();drop('Paper2');time.sleep(.1)
        assert not clouds() and all(frame(n)==now[n] for n in names[:4] if n!='Paper2');print('PASS on its way to another screen',flush=True)
        # One that will not be small gets its room from the others.
        subprocess.Popen([str(exes[4])],cwd=root);until(lambda:find('Paper5') and u.IsWindowVisible(find('Paper5')),12);time.sleep(.3)
        grip('Paper5');glide('Paper5',middle,(x(.55),floor));until(clouds);time.sleep(.2)
        glide('Paper5',(x(.55),floor),(wide*.9,high*.25));time.sleep(.2);drop('Paper5');calm();time.sleep(.3)
        five=frame('Paper5');near=[f for n in names[:4] if (f:=frame(n)) and f!=now[n]]
        for a in near:assert a[2]<=five[0] or five[2]<=a[0] or a[3]<=five[1] or five[3]<=a[1],(five,a)
        print('PASS one with a least size has',five[2]-five[0],'x',five[3]-five[1],'and nothing lies over it',flush=True)
        # In great haste: grips, sweeps and drops at any moment, a window dies in the hand.
        dice=random.Random(5);before=child.memory_full_info().uss/2**20
        for i in range(14):
            n=dice.choice(names);grip(n);glide(n,middle,(x(dice.random()),floor),.08);time.sleep(dice.choice((.1,.17,.3)))
            for _ in range(dice.choice((0,2,5))):glide(n,(x(dice.random()),floor),(x(dice.random()),floor),.06)
            if dice.random()<.5:glide(n,(x(.5),floor),(wide*dice.random(),high*dice.random()*.8),.06)
            if dice.random()<.8:drop(n)
            if dice.random()<.3:post(bar,0x802a,dice.choice((35,17,15)))
        grip('Paper3');glide('Paper3',middle,(x(.5),floor));until(clouds,3) if not clouds() else None
        next(p for p in papers() if p.info['exe'].endswith('Paper3.exe')).kill();time.sleep(.3)
        for _ in range(4):
            if (h:=u.FindWindowW('AetherPortal',None)) and u.IsWindowVisible(h):post(h,0x100,27);time.sleep(.3)
        calm();assert child.is_running();after=child.memory_full_info().uss/2**20
        print('PASS in great haste. USS',round(before,1),'->',round(after,1),flush=True);assert after-before<14
    finally:
        r.close()
        for p in papers():p.kill()
