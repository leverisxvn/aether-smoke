"""Run multi-browser.py on a separate Win32 desktop, never switch the user's desktop."""
import ctypes as c, ctypes.wintypes as w
import subprocess,sys,time,uuid,os
from pathlib import Path

if '--child' in sys.argv:
    import runpy
    name=sys.argv.pop(-1)
    assert sys.argv.pop()=='--child'
    u=c.WinDLL('user32')
    k=c.WinDLL('kernel32')
    u.GetThreadDesktop.restype=w.HANDLE
    u.GetUserObjectInformationW.argtypes=[w.HANDLE,c.c_int,c.c_void_p,w.DWORD,c.POINTER(w.DWORD)]
    buf=c.create_unicode_buffer(256)
    assert u.GetUserObjectInformationW(u.GetThreadDesktop(k.GetCurrentThreadId()),2,buf,c.sizeof(buf),c.byref(w.DWORD()))
    assert name==buf.value and name.startswith('AetherTest')
    out=Path(os.environ['AETHER_RESULTS'])
    pending=out/(name+'.log')
    with pending.open('w',encoding='utf8',buffering=1) as log:
        import contextlib,traceback
        with contextlib.redirect_stdout(log),contextlib.redirect_stderr(log):
            try:
                task='apps-test.py' if '--apps' in sys.argv else 'replacement-test.py' if '--replace-test' in sys.argv else 'multi-browser.py'
                runpy.run_path(str(Path(__file__).with_name(task)),run_name='__main__')
            except SystemExit as e:
                if e.code:raise
            except Exception:
                traceback.print_exc()
                raise
    pending.replace(out/'run.txt')
    sys.exit(0)
u=c.WinDLL('user32')
desktop_name="AetherTest"+uuid.uuid4().hex
u.CreateDesktopW.argtypes=[w.LPCWSTR,c.c_void_p,c.c_void_p,w.DWORD,w.DWORD,c.c_void_p]
u.CreateDesktopW.restype=w.HANDLE
desktop=u.CreateDesktopW(desktop_name,None,None,0,0x1ff,None)
assert desktop
class Startup(c.Structure):
    _fields_=[("cb",w.DWORD),("reserved",w.LPWSTR),("desktop",w.LPWSTR),
        ("title",w.LPWSTR),("fields",w.DWORD*8),("show",w.WORD),("size",w.WORD),
        ("extra",c.c_void_p),("handles",w.HANDLE*3)]
class Child(c.Structure):
    _fields_=[("process",w.HANDLE),("thread",w.HANDLE),("pid",w.DWORD),("tid",w.DWORD)]
k=c.WinDLL('kernel32',use_last_error=True)
k.CloseHandle.argtypes=[w.HANDLE]
k.CreateProcessW.argtypes=[w.LPCWSTR,w.LPWSTR,c.c_void_p,c.c_void_p,w.BOOL,w.DWORD,
                          c.c_void_p,w.LPCWSTR,c.POINTER(Startup),c.POINTER(Child)]

startup=Startup(cb=c.sizeof(Startup),desktop=desktop_name)
child=Child()
cmd=c.create_unicode_buffer(subprocess.list2cmdline([sys.executable,'-X','utf8',*sys.argv,'--child',desktop_name]))
dest=Path(os.environ.get('AETHER_SUITE','results/sessions022'))/('cancel' if '--cancel' in sys.argv else 'priority' if '--priority' in sys.argv else 'edge' if '--edge-load' in sys.argv else 'eco')
if '--replace-test' in sys.argv:dest=Path('results/os1100')/('eco' if '--eco-profile' in sys.argv else 'static' if '--static-desktop' in sys.argv else 'nvidia' if '--vapor-nvidia' in sys.argv else 'intel' if '--vapor-intel' in sys.argv else 'recovery')
if '--rooms' in sys.argv:dest=Path('results/os1100/rooms')
if '--test-dock-only' in sys.argv:dest=Path('results/os1100/minimal')
if '--cycle-test' in sys.argv:dest=Path('results/os1100/cycles')
if '--gpu-test' in sys.argv:
    dest=Path('results/os1100')/('gpu-base' if '--baseline' in sys.argv else 'gpu-intel' if '--vapor-intel' in sys.argv else 'gpu-nvidia' if '--vapor-nvidia' in sys.argv else 'gpu-eco' if '--eco-profile' in sys.argv else 'gpu')
if '--resident-test' in sys.argv:dest=Path('results/os1100')/('resident-base' if '--baseline' in sys.argv else 'resident-one' if '--one-screen' in sys.argv else 'resident')
for n in (1,2):
    if '--finish-'+str(n) in sys.argv:dest=Path('results/os1100')/('volume' if n==1 else 'silver')
if '--shot' in sys.argv:dest=Path('results/os1100/shot-base' if '--baseline' in sys.argv else 'results/os1100/shot')
if '--spam' in sys.argv:dest=Path('results/os1100')/('spam-eco' if '--eco-profile' in sys.argv else 'spam')
if '--game' in sys.argv:dest=Path('results/os1100')/('game-intel' if '--vapor-intel' in sys.argv else 'game')
if '--blow' in sys.argv:dest=Path('results/os1100/blow')
if '--files' in sys.argv:dest=Path('results/os1100/files')
if '--light' in sys.argv:dest=Path('results/os1100/light')
if '--reach' in sys.argv:dest=Path('results/os1100/reach')
if '--keep' in sys.argv:dest=Path('results/os1100/keep')
if '--spaces' in sys.argv:dest=Path('results/os1100/spaces')
if '--open' in sys.argv:dest=Path('results/os1100/open')
if '--suite' in sys.argv:dest=Path('results/os1100/suite')
if '--weave' in sys.argv:dest=Path('results/os1100/weave')
if '--snip' in sys.argv:dest=Path('results/os1100/snip')
if '--enter' in sys.argv:dest=Path('results/os1100/login')
if '--apps' in sys.argv:dest=Path('results/os1100/apps')
if '--trial' in sys.argv:dest=Path('results/os1100/trial')/dest.name
dest.mkdir(exist_ok=True,parents=True)
os.environ['AETHER_RESULTS']=str(dest)
# No test sees or changes what starts with Windows for this user.
os.environ['AETHER_STARTUP_TEST']='Software\\AetherSmokeTest\\live'
# A dark or locked screen is composed a few times a second. Every wait for the
# display is long then, and no number measured there says anything about Aether.
flush=c.WinDLL('dwmapi').DwmFlush
flush()
begin=time.perf_counter()
for _ in range(8):flush()
if time.perf_counter()-begin>.4:
    sys.exit('The screen is off or locked. Unlock it and run this again.')
# Nobody touches the mouse while this runs, so keep the screen on until it ends.
k.SetThreadExecutionState.argtypes=[w.DWORD]
k.SetThreadExecutionState(0x80000003)
if not k.CreateProcessW(sys.executable,cmd,None,None,False,0x08000000,None,None,c.byref(startup),c.byref(child)):
    raise c.WinError(c.get_last_error())
k.CloseHandle(child.thread)
k.WaitForSingleObject.argtypes=[w.HANDLE,w.DWORD]
k.GetExitCodeProcess.argtypes=[w.HANDLE,c.POINTER(w.DWORD)]
code=w.DWORD()
assert k.WaitForSingleObject(child.process,0xffffffff)==0
assert k.GetExitCodeProcess(child.process,c.byref(code))
k.CloseHandle(child.process)
sys.exit(code.value)
