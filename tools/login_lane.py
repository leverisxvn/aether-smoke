"""Aether as the shell of a login, on the private desktop, with a stand-in for Explorer
and a branch of the registry that only this test has."""
import ctypes as c,ctypes.wintypes as w,json,os,subprocess,sys,time,winreg as r
from pathlib import Path
import psutil
BASE='Software\\AetherSmokeTest\\login'
RUN=r'\User\Software\Microsoft\Windows\CurrentVersion\Run'
def clean(path):
    try:
        with r.OpenKey(r.HKEY_CURRENT_USER,path,0,r.KEY_ALL_ACCESS) as k:
            while True:
                try:clean(path+'\\'+r.EnumKey(k,0))
                except OSError:break
        r.DeleteKey(r.HKEY_CURRENT_USER,path)
    except FileNotFoundError:pass
def icons(u,wait,stand,env,lines,seat):
    """A real program puts its icon into the tray of Aether, and hears about presses."""
    assert wait(seat)
    app=subprocess.Popen([stand,'icon'],env=env)
    try:
        wait(lambda:'tray There' in lines('tray'));time.sleep(.5)
        bar=u.FindWindowW('AetherBar',None)
        def panel():
            h=None
            while h:=u.FindWindowExW(None,h,'AetherPortal',None):
                t=c.create_unicode_buffer(64);u.GetWindowTextW(h,t,64)
                if u.IsWindowVisible(h) and t.value=='Aether Tray':return h
        # On the first evening the control panel comes by itself, once.
        h=wait(panel);time.sleep(1.2)
        def at(x,y,right=False):
            rc=w.RECT();u.GetClientRect(h,c.byref(rc))
            m=round(30*u.GetPropW(u.FindWindowW('AetherDesktop',None),'Aether.Desktop.ScaleMilli')/1000)
            one=(rc.right-2*m)/368;l=(int(m+y*one)<<16)|int(m+x*one)
            u.PostMessageW(h,0x200,0,l);time.sleep(.05)
            for m in ((0x204,0x205) if right else (0x201,0x202)):u.PostMessageW(h,m,0,l);time.sleep(.05)
        def look(name):
            from window_shot import stack
            desk=u.FindWindowW('AetherDesktop',None);k=u.GetPropW(desk,'Aether.Desktop.ScaleMilli')/1000
            cloud=None
            while cloud:=u.FindWindowExW(None,cloud,'AetherCloud',None):
                if u.IsWindowVisible(cloud):break
            stack([(desk,None),(cloud,round(114*k)) if cloud else (h,round(30*k))],Path(os.environ['AETHER_RESULTS'])/name)
        look('hello.png');at(100,100);time.sleep(.5)
        u.PostMessageW(bar,0x802a,18,0);wait(lambda:not panel());time.sleep(.6)
        print('PASS the first evening asks for a sky, once',flush=True)
        u.PostMessageW(bar,0x802a,18,0);h=wait(panel);time.sleep(1.2)
        at(250,360);time.sleep(1);look('tray.png')
        at(41,84);wait(lambda:'tray Left' in lines('tray'));time.sleep(1)
        at(41,84,True);wait(lambda:'tray Right' in lines('tray'))
        print('PASS a program sits in the tray of Aether: left and right presses arrive',flush=True)
        time.sleep(.4);look('said.png')
        app.kill();app.wait();time.sleep(4.5)
        n=len(lines('tray'));at(41,84);time.sleep(.5);assert len(lines('tray'))==n
        u.PostMessageW(h,0x100,27,0);time.sleep(.3);u.PostMessageW(h,0x100,27,0);wait(lambda:not panel())
        print('PASS its icon is gone with it',flush=True)
    finally:
        if app.poll() is None:app.kill()
def play(u,exe,tmp,home,wait):
    # An older program would open the real Explorer.
    for name in ('Aether Shell.exe','Aether Bar.exe'):
        assert 'AETHER_SEAT_TEST'.encode() in Path(exe).with_name(name).read_bytes(),'build and copy first'
    csc=Path(os.environ['WINDIR'])/'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
    stand=Path(tmp)/'Curtain.exe';log=Path(tmp)/'curtain.txt';state=Path(tmp)/'AetherSmoke'
    subprocess.run([csc,'/nologo','/target:winexe','/r:System.Windows.Forms.dll','/r:System.Drawing.dll',f'/out:{stand}',Path(__file__).with_name('Curtain.cs')],check=True)
    seat=BASE+r'\Winlogon';ours=f'"{exe}" --login'
    env={**os.environ,'LOCALAPPDATA':str(tmp),'USERPROFILE':str(home),'AETHER_REPLAY_POINTER':'1',
         'AETHER_SEAT_TEST':f'{seat}|{stand}','AETHER_STARTUP_TEST':BASE,'AETHER_CURTAIN':str(log)}
    def lines(kind):return [l for l in log.read_text(encoding='utf8').splitlines() if l.startswith(kind)] if log.exists() else []
    def value():
        try:
            with r.OpenKey(r.HKEY_CURRENT_USER,seat) as k:return r.QueryValueEx(k,'Shell')[0]
        except FileNotFoundError:return None
    def count():
        p=state/'logins';return int(p.read_text()) if p.exists() else 0
    u.GetPropW.argtypes=[w.HWND,w.LPCWSTR];u.GetPropW.restype=c.c_size_t
    def taskbar(own):
        h=None
        while h:=u.FindWindowExW(None,h,'Shell_TrayWnd',None):
            if bool(u.GetPropW(h,'Aether.Guests'))==own:return h
    tray=lambda:taskbar(False)
    def bar(host,old=None):
        for p in host.children():
            if p.pid!=old and p.name()=='Aether Bar.exe':return p
    def shown():
        h=u.FindWindowW('AetherDesktop',None);return h and u.IsWindowVisible(h)
    def close():
        h=wait(tray);u.PostMessageW(h,16,0,0);wait(lambda:not tray())
    hosts=[]
    def gone(app):
        """The host leaves by itself. If not, say what it is showing."""
        try:app.wait(30)
        except subprocess.TimeoutExpired:
            seen=[]
            @c.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
            def each(h,parent):
                pid=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(pid))
                if pid.value==app.pid or parent:
                    t=c.create_unicode_buffer(300);u.GetWindowTextW(h,t,300)
                    k=c.create_unicode_buffer(80);u.GetClassNameW(h,k,80)
                    if u.IsWindowVisible(h):
                        seen.append((k.value,t.value))
                        if not parent:u.EnumChildWindows(h,each,1)
                return True
            u.EnumWindows(each,0)
            raise AssertionError(f'the host stays, and shows {seen}')
    def start():
        app=subprocess.Popen([exe,'--login'],cwd=tmp,env=env);hosts.append(app);return app,psutil.Process(app.pid)
    def twice(n):
        """The second bar ends while it is being born, or the first one takes long to die."""
        for i in range(n):
            with r.CreateKey(r.HKEY_CURRENT_USER,seat) as k:r.SetValueEx(k,'Shell',0,r.REG_SZ,ours)
            # It opens what starts with Windows at that very moment.
            with r.CreateKey(r.HKEY_CURRENT_USER,BASE+RUN) as k:r.SetValueEx(k,'Sample',0,r.REG_SZ,f'"{stand}" one two')
            state.mkdir(exist_ok=True);(state/'shell-v1.json').write_text(json.dumps(dict(before=None,ours=ours)));(state/'logins').unlink(True)
            app,host=start();one=wait(lambda:bar(host));wait(shown);t0=time.perf_counter();one.kill();dead=two=None
            while app.poll() is None and time.perf_counter()-t0<25 and not two:
                if dead is None and not one.is_running():dead=time.perf_counter()-t0
                two=bar(host,one.pid)
            born=time.perf_counter()-t0
            if two:two.kill()
            gone(app);wait(tray);close()
            said=(state/'journal.txt').read_text(encoding='utf8').splitlines()
            print(f'again {i} first gone {dead} second {bool(two)} {born:.2f} s, Explorer {time.perf_counter()-t0:.2f} s',[l[21:] for l in said[-3:]] if born>1 or not two else '',flush=True)
        print('PASS a second chance that dies at birth: Explorer comes, no message waits',flush=True)
    def rest():
        """The bar ends in the middle of what starts with Windows. The next one goes on there."""
        with r.CreateKey(r.HKEY_CURRENT_USER,seat) as k:r.SetValueEx(k,'Shell',0,r.REG_SZ,ours)
        with r.CreateKey(r.HKEY_CURRENT_USER,BASE+RUN) as k:
            r.DeleteValue(k,'Sample')
            for i in range(7):r.SetValueEx(k,f'Item{i}',0,r.REG_SZ,f'"{stand}" item{i} x')
        state.mkdir(exist_ok=True);(state/'shell-v1.json').write_text(json.dumps(dict(before=None,ours=ours)));(state/'logins').unlink(True)
        log.unlink(True);app,host=start();one=wait(lambda:bar(host));wait(lambda:lines('item'));one.kill()
        early=len(lines('item'));two=wait(lambda:bar(host,one.pid));wait(lambda:any('item6' in l for l in lines('item')),40);time.sleep(1)
        got=lines('item');assert len(set(got))==len(got) and early<len(got) and len(got)>=6,(early,got)
        assert (state/'begun').read_text(encoding='utf8').splitlines()[-1]=='.'
        two.kill();gone(app);wait(tray);close()
        with r.CreateKey(r.HKEY_CURRENT_USER,BASE+RUN) as k:
            for i in range(7):r.DeleteValue(k,f'Item{i}')
        print(f'PASS a crash after {early} of 7 programs: the rest is opened, none twice',flush=True)
    def stuck():
        """One that Windows cannot bury: a debugger that never answers holds it."""
        k32=c.WinDLL('kernel32',use_last_error=True)
        with r.CreateKey(r.HKEY_CURRENT_USER,seat) as k:r.SetValueEx(k,'Shell',0,r.REG_SZ,ours)
        state.mkdir(exist_ok=True)
        (state/'shell-v1.json').write_text(json.dumps(dict(before=None,ours=ours)));(state/'logins').unlink(True)
        app,host=start();one=wait(lambda:bar(host));wait(shown);t0=time.perf_counter()
        assert k32.DebugActiveProcess(one.pid),c.get_last_error()
        try:
            one.kill();time.sleep(1);assert one.is_running(),'it was buried after all'
            two=wait(lambda:bar(host,one.pid),20);took=time.perf_counter()-t0;assert one.is_running()
        finally:k32.DebugActiveProcessStop(one.pid)
        assert 'is still there' in (state/'journal.txt').read_text(encoding='utf8')
        two.kill();gone(app);wait(tray);close()
        print(f'PASS one that is ended and stays: Aether is back after {took:.1f} s',flush=True)
    clean(BASE)
    try:
        if '--stuck' in sys.argv:stuck();return
        many=next((int(a[8:]) for a in sys.argv if a.startswith('--again=')),0)
        if many:twice(many);return
        with r.CreateKey(r.HKEY_CURRENT_USER,seat) as k:r.SetValueEx(k,'Shell',0,r.REG_SZ,ours)
        with r.CreateKey(r.HKEY_CURRENT_USER,BASE+RUN) as k:r.SetValueEx(k,'Sample',0,r.REG_SZ,f'"{stand}" one two')
        state.mkdir(exist_ok=True);(state/'shell-v1.json').write_text(json.dumps(dict(before=None,ours=ours)))
        app,host=start();first=wait(lambda:bar(host));wait(shown)
        assert '--login-fallback' in first.cmdline() and count()==1
        wait(lambda:lines('item'))
        assert lines('item')==['item one|two'],lines('item')
        print('PASS login opens the desktop, then what starts with Windows',flush=True)
        icons(u,wait,stand,env,lines,lambda:taskbar(True))
        # A crash of the bar: it comes back by itself, without Explorer.
        first.kill();second=wait(lambda:bar(host,first.pid));wait(shown)
        assert (state/'hello-v1').exists()
        wait(lambda:count()==0,40)
        assert not lines('explorer') and len(lines('item'))==1
        said=(state/'journal.txt').read_text(encoding='utf8')
        assert 'smoke on ' in said and 'the bar ended with ' in said and 'Users' not in said,said
        print('PASS the journal has the chip and the crash, and no paths of the user',flush=True)
        print('PASS one crash: Aether comes back, nothing is started twice, the login counts as good',flush=True)
        second.kill();gone(app);wait(tray)
        # The desktop of Windows needs the old value while it starts. After that it is Aether again.
        assert lines('explorer')==['explorer -'] and value()==ours and count()==1,(lines('explorer'),value(),count())
        print('PASS two crashes: Explorer opens with the old shell set, the next login is Aether again',flush=True)
        close()
        app,host=start();one=wait(lambda:bar(host));wait(shown);one.kill()
        two=wait(lambda:bar(host,one.pid));two.kill();gone(app);wait(tray)
        assert count()==2 and value()==ours
        close()
        app,host=start();gone(app);wait(tray)
        assert value() is None and not (state/'shell-v1.json').exists() and lines('explorer')==['explorer -']*3
        print('PASS two bad logins in a row: the old shell is set again for good',flush=True)
        close()
        twice(2);rest();stuck()
        # The host itself ends: the bar opens Explorer.
        with r.CreateKey(r.HKEY_CURRENT_USER,seat) as k:r.SetValueEx(k,'Shell',0,r.REG_SZ,ours)
        (state/'shell-v1.json').write_text(json.dumps(dict(before=None,ours=ours)))
        app,host=start();last=wait(lambda:bar(host));wait(shown);time.sleep(1);app.kill()
        wait(tray,20);last.wait(15)
        assert value()==ours
        print('PASS the host ends: the bar opens Explorer and leaves',flush=True)
        close()
        def free():
            try:stand.unlink();return True
            except PermissionError:return False
        wait(free)
    finally:
        for a in hosts:
            if a.poll() is None:
                kids=psutil.Process(a.pid).children();a.kill()
                for p in kids:
                    if p.is_running():p.kill()
        # The stand-in would keep its file, and hide what went wrong behind that.
        for p in psutil.process_iter(['exe']):
            if p.info['exe'] and Path(p.info['exe'])==stand:p.kill();p.wait(5)
        clean(BASE)
