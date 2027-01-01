"""A program is blown away, called back, and makes room. Part of replacement-test."""
import ctypes as c,ctypes.wintypes as w,shutil,subprocess,time,psutil
from pathlib import Path

def startup(ram,leave,click,board,alive):
    """Off and back again, in a branch of the registry that only this test has."""
    import os,winreg as r
    base=os.environ['AETHER_STARTUP_TEST'];assert base=='Software\\AetherSmokeTest\\live'
    run=base+r'\User\Software\Microsoft\Windows\CurrentVersion\Run'
    allowed=base+r'\User\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
    def clean(path):
        try:
            with r.OpenKey(r.HKEY_CURRENT_USER,path,0,r.KEY_ALL_ACCESS) as k:
                while True:
                    try:clean(path+'\\'+r.EnumKey(k,0))
                    except OSError:break
            r.DeleteKey(r.HKEY_CURRENT_USER,path)
        except FileNotFoundError:pass
    def state():
        try:
            with r.OpenKey(r.HKEY_CURRENT_USER,allowed) as k:return r.QueryValueEx(k,'Sample')[0][0]
        except FileNotFoundError:return None
    clean(base)
    try:
        with r.CreateKey(r.HKEY_CURRENT_USER,run) as k:r.SetValueEx(k,'Sample',0,r.REG_SZ,r'"C:\Nowhere\Sample.exe" -x')
        popup=ram();click(popup,*board(popup,200,397,440));time.sleep(.9)
        row=lambda:click(popup,*board(popup,200,77,440))
        seen=[state()]
        for _ in range(3):row();time.sleep(.5);seen.append(state())
        assert seen==[None,3,2,3],seen
        for _ in range(2):click(popup,*board(popup,130,427,440));time.sleep(.6)
        assert state() is None and alive()
        print('PASS an item that starts with Windows goes off, on, off and back as it was',flush=True)
        leave(popup)
    finally:clean(base)

def play(u,desk,bar,size,scale,child,post,portal,wait,click,board,closed):
    root=Path('out/blowtest').resolve();root.mkdir(exist_ok=True)
    exe=root/'Probe.exe';mode=root/'mode'
    subprocess.run([r'C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe','/nologo','/target:winexe','/platform:x64',
        '/out:'+str(exe),'/r:System.Windows.Forms.dll',str(Path(__file__).with_name('Probe.cs'))],check=True)
    # Only this copy, which nobody else starts.
    def probes():
        out=[]
        for p in psutil.process_iter(['exe']):
            if p.info['exe'] and Path(p.info['exe'])==exe:out.append(p)
        return out
    u.WindowFromPoint.argtypes=[w.POINT];u.WindowFromPoint.restype=w.HWND;u.GetAncestor.argtypes=[w.HWND,w.UINT];u.GetAncestor.restype=w.HWND
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    k=c.WinDLL('kernel32');k.OpenProcess.restype=w.HANDLE;k.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD]
    k.GetProcessInformation.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD];k.CloseHandle.argtypes=[w.HANDLE]
    def rank(pid):
        h=k.OpenProcess(0x1000,False,pid);n=w.ULONG();assert k.GetProcessInformation(h,0,c.byref(n),4);k.CloseHandle(h);return n.value
    # Windows tells this to a shell on the desktop of a user, but not on this one.
    hook=u.RegisterWindowMessageW('SHELLHOOK');find=lambda:u.FindWindowW(None,'Probe')
    def count():
        post(bar,hook,1);time.sleep(.15);return u.GetPropW(desk,'Aether.Desktop.TaskCount') or 0
    def shown():return (win:=find()) and u.IsWindowVisible(win) and count()==1
    def tile():
        n=1;wide=round(size.right/scale);start=(wide-(8+n)*41-20)//2
        return (start+8*41+20+20)*scale,size.bottom-30*scale
    def at(x,y):return int(x)+(int(y)<<16)
    def drag(up,end=True):
        x,y=tile();post(desk,513,1,at(x,y))
        for i in range(1,13):post(desk,512,1,at(x+i*2,y-up*scale*i/12));time.sleep(.012)
        if end:post(desk,514,0,at(x+24,y-up*scale))
    def ram():
        post(bar,0x802a,23);popup=portal('Vitals');time.sleep(1.6)
        click(popup,*board(popup,324,68,440));time.sleep(1.2);return popup
    def leave(popup):
        for _ in range(2):post(popup,0x100,27);time.sleep(.3)
        closed()
    def alive():return child.is_running()
    def level():
        """The smoke is as deep as the memory is full, and sinks when some is given back."""
        wet=lambda:u.GetPropW(desk,'Aether.Desktop.Wet')
        near=lambda:abs(wet()-psutil.virtual_memory().percent*10)<25
        wait(near);before=wet()
        most=min(2<<30,psutil.virtual_memory().available//4)
        hold=subprocess.Popen(['python','-c',f'import time;b=bytearray({most});b[::4096]=b"1"*len(b[::4096]);time.sleep(30)'])
        try:
            want=most*1000//psutil.virtual_memory().total
            wait(lambda:wet()>before+want*.6,15);full=wet()
        finally:hold.kill();hold.wait()
        wait(lambda:wet()<full-want*.6,15)
        print('PASS the level of the smoke follows the memory:',before,'->',full,'->',wet(),flush=True)
    startup(ram,leave,click,board,alive)
    try:
        assert not probes(),'an old probe still runs'
        mode.write_text('ok');subprocess.Popen([str(exe)],cwd=root)
        level();wait(shown);time.sleep(4);assert alive()
        old=probes()[0]
        drag(30);time.sleep(.6);assert old.is_running(),'a short way brings it back'
        drag(150,False);post(desk,0x100,27);post(desk,514,0,0);time.sleep(.6);assert old.is_running(),'Esc keeps it'
        t=time.perf_counter();drag(150);wait(lambda:not probes())
        print('PASS blown away after',round(1000*(time.perf_counter()-t)),'ms, its own way',flush=True)
        wait(lambda:count()==0)
        popup=ram();click(popup,*board(popup,200,157,440));wait(probes)
        print('PASS called back',flush=True);leave(popup)
        wait(shown);time.sleep(6)
        # It makes room when nobody sees it, and gets everything back.
        new=probes()[0];before=rank(new.pid)
        print('priority of memory at the start',before,'of the smoke',rank(child.pid),flush=True)
        popup=ram();click(popup,*board(popup,386,433,440));time.sleep(.3);leave(popup)
        win=wait(lambda:u.FindWindowW(None,'Probe'));u.ShowWindow(win,6)
        wait(lambda:rank(new.pid)<before,25);low=rank(new.pid)
        t=time.perf_counter();u.ShowWindow(win,9);u.SetWindowPos(win,-1,0,0,0,0,3);time.sleep(.2);print("on top",(lambda q:u.GetAncestor(q,2)==win)(u.WindowFromPoint(w.POINT(300,300))),flush=True);wait(lambda:rank(new.pid)==before)
        print('PASS made room: priority of memory',before,'->',low,'->',before,'back after',round(time.perf_counter()-t,1),'s',flush=True)
        # Its answer counts.
        mode.write_text('refuse');u.SetForegroundWindow(win);drag(150);time.sleep(23)
        assert new.is_running() and u.IsWindowVisible(win) and alive()
        print('PASS a program that says no stays',flush=True)
        # What eases when Aether goes is checked by the caller: it is minimised now.
        u.ShowWindow(win,6);wait(lambda:rank(new.pid)<before,25)
        def after():
            wait(lambda:rank(new.pid)==before);print('PASS everything is given back when Aether goes',flush=True)
        return after,lambda:[p.kill() for p in probes()]
    except BaseException:
        for p in probes():p.kill()
        raise
