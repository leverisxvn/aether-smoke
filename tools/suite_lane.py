"""The apps of Aether inside the shell: found, opened, seen on the strip with a face of
their own, pinned, closed and opened again from the pin. Part of replacement-test."""
import ctypes as c,ctypes.wintypes as w,json,os,shutil,time,psutil
from pathlib import Path
from reach_lane import Reader

def play(u,desk,bar,child,post,portal,wait,closed,exe,home):
    from window_shot import stack,grab
    folder=Path(os.environ['AETHER_RESULTS']);r=Reader();log=[]
    app=exe.with_name('Aether App.exe');assert app.is_file()
    root=Path('out/suitetest').resolve();assert root.name=='suitetest'
    if root.exists():shutil.rmtree(root)
    root.mkdir();(root/'Thư mục con').mkdir();(root/'Ghi chép.txt').write_text('Khói\n',encoding='utf8')
    u.GetWindowThreadProcessId.argtypes=[w.HWND,c.POINTER(w.DWORD)]
    before={p.pid for p in psutil.process_iter()}
    def ours():
        # Only those that this test has started.
        out={}
        h=None
        while h:=u.FindWindowExW(None,h,'AetherApp',None):
            n=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(n))
            if u.IsWindowVisible(h) and n.value not in before and Path(psutil.Process(n.value).exe()).samefile(app):out[h]=n.value
        return out
    def tell():
        # Windows says nothing about new windows on a desktop of its own, so the test does.
        post(bar,0x8000+43,1)
    def kind(h):return u.GetPropW(h,'Aether.App')
    def names(h):return [p['name'] for p in r.ask('list',h)['parts']]
    def has(h,word):return lambda:any(word in n for n in names(h))
    def key(h,k):post(h,0x100,k);time.sleep(.05)
    def write(h,text):
        for ch in text:post(h,0x102,ord(ch));time.sleep(.015)
    def find(text,name,number):
        """From the search of Start to a window that stands."""
        post(bar,0x802a,17);h=portal('Start');write(h,text)
        full=wait(lambda:next((n for n in names(h) if n.split(',')[0].startswith(name)),None))
        r.ask('press',h,full);t=time.perf_counter()
        win=wait(lambda:next((x for x in ours() if kind(x)==number),None));log.append((name,round((time.perf_counter()-t)*1000)))
        closed();tell();return win
    def leave(win):
        pid=ours()[win];post(win,0x10,0);wait(lambda:not psutil.pid_exists(pid));wait(lambda:win not in ours());tell()
    try:
        # The eight of them stand in the list, each one with a picture.
        post(bar,0x802a,17);h=portal('Start');write(h,'aether')
        for x in ('Tệp','Máy','Giấy','Ảnh','PDF','Phim','Quay','Tính'):wait(has(h,x))
        time.sleep(.6)
        stack([(desk,None),(u.FindWindowW('AetherCloud',None),None)],folder/'found.png')
        for _ in range(2):key(h,27);time.sleep(.2)
        closed()
        count=lambda:u.GetPropW(desk,'Aether.Desktop.TaskCount')
        n0=count();assert has(desk,'Giấy')() and has(desk,'Tính')() and not has(desk,'Notepad')() and not has(desk,'Calculator')()
        paper=find('doc sach','PDF',5)
        wait(lambda:count()==n0+1)
        # On the strip it is called by its name, not by that of the program.
        wait(has(desk,'PDF'));assert not has(desk,'Aether App')();time.sleep(1)
        files=find('tep','Tệp',1);wait(lambda:count()==n0+2);time.sleep(1.2)
        stack([(desk,None)],folder/'strip.png')
        print('PASS found, opened, and two apps of one program are two on the strip',log,flush=True)
        x,y,a,b=next(p for p in r.ask('list',desk)['parts'] if p['name'].startswith('PDF'))['box']
        spot=(int(y+b/2)&0xffff)<<16|int(x+a/2)&0xffff
        post(desk,0x200,0,spot);time.sleep(.7);post(desk,0x204,2,spot);post(desk,0x205,0,spot);h=portal('Menu');time.sleep(.5)
        stack([(desk,None),(u.FindWindowW('AetherCloud',None),None)],folder/'menu.png')
        r.ask('press',h,next(n for n in names(h) if n.startswith('Ghim')));closed()
        leave(paper);wait(lambda:count()==n0+1);time.sleep(.8);assert has(desk,'PDF')();stack([(desk,None)],folder/'pinned.png')
        entry=next(n for n in names(desk) if n.startswith('PDF'))
        t=time.perf_counter();r.ask('press',desk,entry)
        paper=wait(lambda:next((x for x in ours() if kind(x)==5),None));log.append(('from the pin',round((time.perf_counter()-t)*1000)))
        tell();print('PASS pinned as itself, and opened again from the pin',flush=True)
        time.sleep(.5)
        leave(paper);leave(files);assert child.is_running() and u.IsWindowVisible(desk)
        # The page of the machine leads to the app of the machine.
        post(bar,0x802a,17);h=portal('Start');write(h,'task man');wait(has(h,'Máy'));key(h,27);time.sleep(.2);key(h,27);closed()
        # In great haste: open, open, close.
        for i in range(8):
            post(bar,0x802a,17);h=portal('Start');write(h,('notepad','quay','calculator','pdf')[i%4]);wait(has(h,('Giấy','Quay','Tính','PDF')[i%4]))
            key(h,13);closed()
            if i%2:
                for win in list(ours()):post(win,0x10,0)
        wait(lambda:ours());time.sleep(1)
        for win in list(ours()):post(win,0x10,0)
        wait(lambda:not ours());assert child.is_running()
        print('PASS eight in haste. ms from the press to the window',log,flush=True)
    finally:
        for win,pid in ours().items():psutil.Process(pid).kill()
        r.close()
    shutil.rmtree(root)
