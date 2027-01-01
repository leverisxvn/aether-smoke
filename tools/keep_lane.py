"""The tray, the places and the search of Start. Part of replacement-test.
The clipboard belongs to the user, so nothing here copies or pastes."""
import ctypes as c,ctypes.wintypes as w,json,os,shutil,struct,time
from pathlib import Path
from reach_lane import Reader

def drop(u,h,paths):
    """Files that are let go over a window, as Explorer does it."""
    k=c.WinDLL('kernel32');k.GlobalAlloc.restype=k.GlobalLock.restype=c.c_void_p
    k.GlobalAlloc.argtypes=[w.UINT,c.c_size_t];k.GlobalLock.argtypes=k.GlobalUnlock.argtypes=[c.c_void_p]
    data=struct.pack('<IiiII',20,60,60,0,1)+('\0'.join(map(str,paths))+'\0\0').encode('utf-16-le')
    m=k.GlobalAlloc(0x2042,len(data));c.memmove(k.GlobalLock(m),data,len(data));k.GlobalUnlock(m)
    assert u.PostMessageW(h,0x233,m,0)

def play(u,desk,bar,child,post,portal,wait,closed,cloud,home,exe):
    from window_shot import stack
    folder=Path(os.environ['AETHER_RESULTS']);r=Reader()
    root=Path('out/keeptest').resolve();assert root.name=='keeptest'
    if root.exists():shutil.rmtree(root)
    root.mkdir();files=[root/n for n in ('Bản vẽ.txt','Kế hoạch.txt','Ngân sách.txt')]
    for f in files:f.write_text('x')
    deep=root/'Dự án/Nhà số 4/Tầng 2';deep.mkdir(parents=True);(deep/'Mặt bằng.pdf').write_text('x')
    def parts(h):return r.ask('list',h)['parts']
    def names(h):return [p['name'] for p in parts(h)]
    def has(h,word):return lambda:any(word in n for n in names(h))
    def open_():
        win=None
        while win:=u.FindWindowExW(None,win,'AetherPortal',None):
            if u.IsWindowVisible(win):return win
    def shot(h,name):
        time.sleep(.5);stack([(desk,None),cloud(h)],folder/name)
    def key(h,k):post(h,0x100,k);time.sleep(.05)
    def write(h,text):
        for ch in text:post(h,0x102,ord(ch));time.sleep(.02)
    fixtures=[u.CreateWindowExW(0,'STATIC',f'Aether fixture {n}',0x10cf0000,150+n*380,150,330,240,None,None,None,None) for n in (1,2)]
    def rect(h):
        a=w.RECT();u.GetWindowRect(w.HWND(h),c.byref(a));return a.left,a.top,a.right,a.bottom
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    try:
        # Files let go on the desktop come into the tray, and the tray comes with them.
        drop(u,desk,files);h=portal('Keep');wait(has(h,'Bản vẽ'));shot(h,'keep.png')
        write(h,'ke');wait(lambda:not has(h,'Bản vẽ')() and has(h,'Kế hoạch')());key(h,27)
        wait(has(h,'Bản vẽ'))
        # Another number is another list of the same panel.
        post(bar,0x802a,34);closed()
        post(bar,0x802a,9);h=portal('Keep');wait(has(h,'Bản vẽ'))
        post(bar,0x802a,12);wait(lambda:not has(h,'Bản vẽ')());assert open_()==h
        post(bar,0x802a,9);wait(has(h,'Bản vẽ'))
        r.ask('press',h,next(n for n in names(h) if n.startswith('Bỏ khỏi khay') and 'Ngân' in n))
        wait(lambda:not has(h,'Ngân sách')());assert all(f.exists() for f in files)
        key(h,27);closed();assert child.is_running()
        print('PASS files kept, found, and let go; none of them has moved',flush=True)
        # Two windows are meant, kept as a place, pushed away and called back.
        post(bar,0x802a,35);h=portal('Desks');wait(has(h,'fixture 2'))
        for n in (1,2):
            r.ask('press',h,next(x for x in names(h) if f'fixture {n}' in x));time.sleep(.2)
        shot(h,'desks.png');r.ask('press',h,'Bàn 1')
        file=home/'AetherSmoke/workspaces/desk-1-v1.json';wait(file.exists)
        wait(has(h,'2 cửa sổ'));shot(h,'saved.png')
        assert 'fixture' not in file.read_text(encoding='utf8')
        old=[rect(f) for f in fixtures];key(h,27);closed()
        for f in fixtures:u.SetWindowPos(f,0,700,500,200,160,0x14)
        assert [rect(f) for f in fixtures]!=old
        post(bar,0x802a,35);h=portal('Desks');wait(has(h,'2 cửa sổ'))
        # Pressed, it would be put away. Its menu calls the windows to their places.
        r.ask('press',h,next(n for n in names(h) if n.startswith('Thêm')));wait(has(h,'Gọi lại'))
        r.ask('press',h,'Gọi lại');closed();wait(lambda:[rect(f) for f in fixtures]==old)
        print('PASS a place is kept, and its windows come back to it',flush=True)
        # Another name, from the keys.
        post(bar,0x802a,35);h=portal('Desks');wait(has(h,'2 cửa sổ'))
        r.ask('press',h,next(n for n in names(h) if n.startswith('Thêm')));wait(has(h,'Đổi tên'))
        shot(h,'about.png');r.ask('press',h,'Đổi tên');wait(has(h,'Tên mới'));write(h,'Khói');key(h,13)
        wait(has(h,'Khói'));print('PASS a place has another name',flush=True)
        key(h,27);closed()
        # A letter on the desktop is the first one of a search, and the search knows all.
        post(desk,0x102,ord('k'));h=portal('Start');wait(lambda:next(p for p in parts(h) if p['kind']=='Edit')['value']=='k')
        write(h,'hoi');wait(has(h,'Khói'));shot(h,'found.png')
        for _ in range(4):key(h,8)
        write(h,'fixture');wait(has(h,'Aether fixture 1'))
        for _ in range(7):key(h,8)
        write(h,'bluet');wait(has(h,'Bluetooth'))
        for _ in range(5):key(h,8)
        # A file far down, that nobody has told Aether about.
        write(h,'mat bang');wait(has(h,'Mặt bằng'));shot(h,'deep.png');index=home/'AetherSmoke/names-a.bin';assert index.exists()
        for _ in range(8):key(h,8)
        for _ in range(2):key(h,27);time.sleep(.2)
        closed();print('PASS one search for places, windows, settings and files far down',flush=True)
        # The menu of a folder in Explorer starts the program with it. The Aether that runs takes it.
        import subprocess
        def ask(path):return subprocess.run([exe,'--bar','--folder='+str(path)],timeout=9).returncode
        (root/'Trong đây').mkdir();assert ask(root)==0;h=portal('Files');wait(has(h,'Kế hoạch'));shot(h,'asked.png')
        assert ask(root/'Trong đây')==0;wait(lambda:not has(h,'Kế hoạch')());assert open_()==h
        key(h,27);closed();print('PASS a folder that Explorer asks for, twice, in one panel',flush=True)
        # In great haste.
        for n in range(48):post(bar,0x802a,(34,35,9,17,12,20)[n%6]);time.sleep((.02,.06,.13)[n%3])
        time.sleep(1)
        for _ in range(3):
            if h:=open_():key(h,27);time.sleep(.3)
        closed();assert child.is_running() and u.IsWindowVisible(desk)
        print('PASS all of them in great haste',flush=True)
    finally:
        r.close()
        for f in fixtures:u.DestroyWindow(f)
    shutil.rmtree(root)
