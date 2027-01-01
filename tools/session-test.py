"""Recreate two test HWNDs in reverse order and restart the actual Bar.
No physical keystrokes, user profile writes, clipboard or external launches.
"""
import ctypes as c, ctypes.wintypes as w, subprocess as sp
import csv,time,uuid,tempfile,sys,os,json
from pathlib import Path
from profile import sample
dest=Path(sys.argv[1] if len(sys.argv)>1 else "results/v07")
dest.mkdir(exist_ok=True,parents=True)
u=c.WinDLL("user32")
u.SetProcessDpiAwarenessContext(c.c_void_p(-4))
u.CreateWindowExW.restype=w.HWND
u.FindWindowExW.restype=w.HWND
u.FindWindowExW.argtypes=[w.HWND,w.HWND,w.LPCWSTR,w.LPCWSTR]
u.GetWindowThreadProcessId.argtypes=[w.HWND,c.POINTER(w.DWORD)]
prefix="aethersession"+uuid.uuid4().hex
fixtures={}
app=bar=None
rows=[]
def close_windows():
    for h in fixtures.values():u.DestroyWindow(h)
    fixtures.clear()
def make(order):
    for i in order:
        x,y=((80,95),(525,167))[i] if order[0]==0 else ((300,245),(645,355))[i]
        h=u.CreateWindowExW(0,"STATIC",prefix+str(i),0x00cf0000,x,y,416+i*37,284+i*11,None,None,None,None)
        assert h
        u.ShowWindow(h,4)
        fixtures[i]=h
def bounds():
    r=w.RECT()
    result=[]
    for i in range(2):
        assert u.GetWindowRect(fixtures[i],c.byref(r))
        result.append((r.left,r.top,r.right,r.bottom))
    return result
def pump(seconds):
    end=time.monotonic()+seconds
    msg=w.MSG()
    while time.monotonic()<end:
        while u.PeekMessageW(c.byref(msg),None,0,0,1):
            u.TranslateMessage(c.byref(msg))
            u.DispatchMessageW(c.byref(msg))
        time.sleep(.004)
def wait(ok):
    for _ in range(250):
        assert app.poll() is None
        pump(.014)
        if ok():return
    raise TimeoutError(ok)
def find():
    global bar,scale
    h=None
    while h:=u.FindWindowExW(None,h,"AetherBar",None):
        pid=w.DWORD()
        u.GetWindowThreadProcessId(h,c.byref(pid))
        if app.pid==pid.value and u.IsWindowVisible(h):
            rect=w.RECT()
            assert u.GetWindowRect(h,c.byref(rect))
            scale=(rect.right-rect.left)/624
            bar=h
            return True
def launch(root):
    global app,bar,clock
    bar=None
    clock=time.perf_counter()
    app=sp.Popen([os.getenv("AETHER_SESSION_EXE","dist/Aether Bar.exe"),"--bar","--always-show",*sys.argv[2:]],env={**os.environ,"LOCALAPPDATA":root})
    wait(find)
    pump(.25)
def post(msg,key=0,x=0,y=0):
    assert u.PostMessageW(bar,msg,key,round(x*scale)+65536*round(y*scale))
def click(x,y,delay=.14):
    post(0x201,1,x,y);post(0x202,0,x,y);pump(delay)
def type_query(text):
    for ch in text:post(0x102,ord(ch))
    pump(.29)
def measure(session,name):
    rows.append([session,name,round(time.perf_counter()-clock,3),*sample(app)])
def shutdown():
    if app is not None and app.poll() is None:
        if bar:post(0x10)
        try:assert app.wait(timeout=3)==0
        except sp.TimeoutExpired:app.terminate();app.wait();raise
def run_sessions():
    with tempfile.TemporaryDirectory(prefix="AetherSession-") as temp:
        folder=Path(temp)/"AetherSmoke"
        slot=folder/"workspaces/desk-1-v1.json"
        try:
            make([0,1])
            wanted=bounds()
            launch(temp)
            measure(1,"rail")
            click(489,419,.58)
            type_query(prefix)
            # A unique query isolates these two fixtures. Do not arrange any window here.
            click(42,159);click(236,159);click(332,46,.4)
            wait(slot.is_file)
            raw=slot.read_text(encoding="utf-8")
            doc=json.loads(raw)
            assert len(doc)==2 and prefix not in raw
            assert all(Path(r["key"]["exe"]).samefile(sys.executable) and r["key"]["class"].lower()=="static" for r in doc)
            assert not any(k in raw for k in ['"pid"','"hwnd"','"thread"'])
            measure(1,"saved")
            shutdown()
            old=set(fixtures.values())
            close_windows()
            make([1,0])
            assert old.isdisjoint(fixtures.values())
            original=bounds()
            assert original!=wanted
            launch(temp)
            measure(2,"reopened")
            assert bounds()==original
            click(436,419,.62)
            type_query("ws: 1")
            assert bounds()==original
            # Verify identities again before submitting the restore.
            assert slot.read_text(encoding="utf-8")==raw
            post(0x100,13)
            wait(lambda:bounds()==wanted)
            measure(2,"restored")
            print("PASS two Bar processes, two recreated windows, reverse order, both rectangles, no move on load or search.")
            click(489,419,.52)
            click(524,46)
            wait(lambda:bounds()==original)
            post(0x205,0,332,46)
            wait(lambda:not slot.exists())
            print("PASS grouped undo and durable removal.")
            measure(2,"removed")
            signals=folder/"inbox"
            signals.mkdir(exist_ok=True)
            for i in range(8):
                (signals/(uuid.uuid4().hex+".signal")).write_text("Codex · Mẫu "+str(i),encoding="utf8")
            wait(lambda:not list(signals.glob("*.signal")))
            click(101,419,.45);click(374,46,.45)
            measure(2,"inbox")
            click(478,46);click(525,46);post(0x100,46)
            for i in range(3):
                click(436,419,.45);type_query("tb: mau")
                measure(2,"query")
                click(489,419,.45);type_query(prefix)
                measure(2,"windows")
                click(101,419,.45);click(374,46,.45)
                measure(2,"inbox")
            assert bounds()==original and not slot.exists()
            print("PASS drained eight local signals, notifications, scoped query and window cycling. Peak WS MiB",round(max(r[-1] for r in rows),2))
            with (dest/"sessions.csv").open("w",newline="") as f:
                writer=csv.writer(f)
                writer.writerow(["session","step","seconds","cpu_ms","ws_mib","private_mib","peak_ws_mib"])
                writer.writerows(rows)
        finally:
            shutdown()
            close_windows()


if __name__=="__main__":
    run_sessions()
