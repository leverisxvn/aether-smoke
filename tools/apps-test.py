"""The apps of Aether as real windows on the private test desktop: how long until one
sees them, what they weigh, whether they rest, whether they close, and a recording of a
window of this test. Everything they remember goes into a folder of this test."""
import ctypes as c, ctypes.wintypes as w
import json,math,os,shutil,struct,subprocess,sys,time,wave
from pathlib import Path
import numpy as np
import psutil
from PIL import Image
sys.path.insert(0,str(Path(__file__).parent))
from window_shot import grab

u=c.WinDLL('user32')
u.FindWindowExW.argtypes=[w.HWND,w.HWND,w.LPCWSTR,w.LPCWSTR];u.FindWindowExW.restype=w.HWND
u.PostMessageW.argtypes=[w.HWND,w.UINT,w.WPARAM,w.LPARAM]
u.GetWindowThreadProcessId.argtypes=[w.HWND,c.POINTER(w.DWORD)]
u.GetWindowDisplayAffinity.argtypes=[w.HWND,c.POINTER(w.DWORD)]
for f in (u.IsWindowVisible,u.GetDpiForWindow,u.IsWindow):f.argtypes=[w.HWND]
exe=Path(os.environ.get('AETHER_APP','out/shell/Aether App.exe')).resolve()
out=Path(os.environ['AETHER_RESULTS']);root=Path('out/apptest').resolve()
assert root.name=='apptest'
if root.exists():shutil.rmtree(root)
files=root/'Phim ngắn';files.mkdir(parents=True);local=root/'local';local.mkdir()
env={**os.environ,'LOCALAPPDATA':str(local)}
quiet={'creationflags':0x08000000}

# Things to open, all made here.
for n in ('Cảnh 1','Cảnh 2','Nhạc nền'):(files/n).mkdir()
for i in range(12):(files/f'Phân cảnh {i+1:02}.txt').write_text('một hai ba\n'*40*(i+1),encoding='utf8')
(files/'Kịch bản.md').write_text('# Kịch bản\n\n'+'Trời sáng dần. Khói đi qua mặt hồ.\n'*300,encoding='utf8')
y,x=np.mgrid[0:1600,0:2560].astype('f4')
v=np.clip(60+90*np.sin(x/310+np.sin(y/170)*2)+50*np.cos(y/230-x/700),0,255)
picture=Image.fromarray(np.stack([v,v*.95,v*.88],-1).astype('u1'));picture.save(files/'Hồ.png');picture.save(files/'Hồ.jpg',quality=92)
picture.resize((1240,1754)).save(files/'Sách.pdf',save_all=True,append_images=[picture.resize((1240,1754)).rotate(180)]*5)
with wave.open(str(files/'Tiếng.wav'),'wb') as f:
    # As quiet as nothing: a test is not to be heard.
    f.setparams((2,2,48000,48000*20,'NONE',''));f.writeframes(b'\0'*48000*20*4)
# The program of the tests of the apps knows how to write a film and how to look into one.
tests=os.environ.get('AETHER_APP_TESTS')
def helper(name,**more):
    r=subprocess.run([tests,name,'--ignored','--nocapture','--exact'],env={**env,**more},capture_output=True,text=True,encoding='utf8',timeout=60,**quiet)
    assert r.returncode==0,(name,r.stdout[-900:],r.stderr[-900:]);return r.stdout
if tests:
    # The same film serves every run.
    film=Path('out/quick/Phim.mp4')
    if not film.exists():helper('app::reel::tests::a_film_to_play',AETHER_FILM=str(film.resolve()))
    shutil.copy(film,files/'Phim.mp4')
part=next((a[7:] for a in sys.argv if a.startswith('--part=')),'')

# Whatever happens, no window of this test stays behind.
import atexit
mine=[]
@atexit.register
def leave():
    for p in mine:
        if p.poll() is None:p.kill()
def window(pid):
    h=None
    while h:=u.FindWindowExW(None,h,'AetherApp',None):
        n=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(n))
        if n.value==pid and u.IsWindowVisible(h):return h
def wait(f,s=8,what='it'):
    end=time.perf_counter()+s
    while time.perf_counter()<end:
        if v:=f():return v
        time.sleep(.002)
    raise AssertionError('waited in vain for '+what)
def start(*args):
    t=time.perf_counter();p=subprocess.Popen([exe,*map(str,args)],env=env,**quiet);mine.append(p)
    h=wait(lambda:window(p.pid) or p.poll() is not None,what=args[0]);assert h is not True,(args,p.returncode)
    return p,h,(time.perf_counter()-t)*1000
def post(h,m,a=0,b=0):u.PostMessageW(h,m,a,b)
def click(h,x,y,twice=False):
    k=u.GetDpiForWindow(h)/96;at=int(x*k)&0xffff|(int(y*k)&0xffff)<<16
    post(h,0x200,0,at);time.sleep(.05)
    post(h,0x201,1,at);post(h,0x202,0,at)
    if twice:post(h,0x203,1,at);post(h,0x202,0,at)
    time.sleep(.05)
def write(h,text):
    for ch in text:post(h,0x102,ord(ch));time.sleep(.01)
def end(p,h):
    t=time.perf_counter();post(h,0x10)
    assert p.wait(8)==0,p.returncode
    return (time.perf_counter()-t)*1000
def picture_of(h,name):
    im,ok=grab(h);im.convert('RGB').save(out/(name+'.png'));return im
def weight(p):
    q=psutil.Process(p.pid);m=q.memory_full_info()
    loaded={Path(x.path).name.lower() for x in q.memory_maps()}
    return round(m.uss/2**20,1),round(m.rss/2**20,1),sorted(loaded&{'d3d11.dll','nvwgf2umx.dll','igd10iumd64.dll','igd10um64xe.dll','mfmediaengine.dll','d3d10warp.dll'})
def rest(p,s=2.5):
    q=psutil.Process(p.pid);a=sum(q.cpu_times()[:2]);time.sleep(s);return round((sum(q.cpu_times()[:2])-a)/s*100,2)

table={}
kinds=[('files',files),('tasks',),('notes',files/'Kịch bản.md'),('look',files/'Hồ.png'),('book',files/'Sách.pdf'),('record',),('sum',),('play',files/'Tiếng.wav')]
if (files/'Phim.mp4').exists():kinds.append(('play',files/'Phim.mp4'))
if part=='rest':
    # Which thread does something while nobody does anything.
    kinds=[];all_=[]
    for a in (('files',files),('tasks',),('notes',files/'Kịch bản.md'),('record',),('sum',),('look',files/'Hồ.png'),('play',files/'Tiếng.wav')):all_.append((a[0],*start(*a)[:2]))
    time.sleep(6)
    def threads(p):return {t.id:t.user_time+t.system_time for t in psutil.Process(p.pid).threads()}
    was=[threads(p) for _,p,_ in all_];time.sleep(5)
    for (name,p,h),a in zip(all_,was):
        b=threads(p);busy=sorted((round((b[i]-a.get(i,0))/5*100,2) for i in b),reverse=True);print(name,'percent of a core',round(sum(busy),2),busy[:6],flush=True)
    for name,p,h in all_:end(p,h)
if part=='parts':
    # What of Windows comes into the app, and when.
    kinds=[];p,h,_=start('notes',files/'Kịch bản.md');q=psutil.Process(p.pid);seen=set();t0=time.perf_counter()
    while time.perf_counter()-t0<4:
        now={Path(x.path).name.lower() for x in q.memory_maps()};new=now-seen
        if new:print(round(time.perf_counter()-t0,2),'threads',q.num_threads(),len(new) if not seen else sorted(new),flush=True)
        seen|=now;time.sleep(.02)
    end(p,h)
for args in kinds:
    name=args[0]+('-'+args[1].suffix[1:] if args[0]=='play' else '')
    warm=[]
    for turn in range(3):
        p,h,ms=start(*args);warm.append(round(ms))
        if turn==0:
            clear=[]
            for i in range(9):
                im,_=grab(h);a=np.asarray(im)[...,3];clear.append(round(float(a.mean())));
                if i==3:im.save(out/(name+'-opens.png'))
                time.sleep(.03)
        if turn<2:
            time.sleep(.5);end(p,h);continue
        time.sleep(2.4)
        # Taking a picture makes Windows load its drawing parts into the app: weigh it first.
        mb,all_mb,parts=weight(p);cpu=rest(p);q=psutil.Process(p.pid);threads=q.num_threads()
        # Names of programs of this machine stay out of the pictures.
        if name!='tasks':picture_of(h,name)
        shut=end(p,h)
        table[name]=dict(ms=warm,clear=clear,own_mb=mb,all_mb=all_mb,cpu=cpu,threads=threads,closes=round(shut),parts=parts)
        print(name,json.dumps(table[name],ensure_ascii=False),flush=True)
if table:(out/'apps.json').write_text(json.dumps(table,indent=1,ensure_ascii=False),encoding='utf8')

# What was written and not saved is there again.
p,h,_=start('notes');time.sleep(.6);write(h,'Khói không tan');time.sleep(1.2);p.kill();p.wait()
p,h,_=start('notes');time.sleep(.9);picture_of(h,'notes-back')
kept=[f for f in local.rglob('*') if f.is_file() and 'Khói không tan'.encode() in f.read_bytes()]
assert kept,'the draft is gone';print('PASS a draft outlives a stop of the app',flush=True)
end(p,h)

# A sum that was kept, and the line below that stands on it.
p,h,_=start('sum');time.sleep(.6)
for s in ('gia = 200','gia + 10%'):write(h,s);post(h,0x100,13);time.sleep(.3)
write(h,'5 ft 10 in sang cm');time.sleep(.5);picture_of(h,'sum-kept');end(p,h)
kept=next(local.rglob('sums.txt')).read_text(encoding='utf8').split('\n');assert kept==['gia = 200','gia + 10%'],kept
p,h,_=start('sum');time.sleep(.9);picture_of(h,'sum-back');end(p,h);print('PASS sums are kept',flush=True)

# The other pages of the machine. No pictures of the services: they are those of this machine.
p,h,_=start('tasks');time.sleep(1.2);click(h,372,23);time.sleep(2.5)
mb,_,_=weight(p);cpu=rest(p);assert mb<30 and cpu<6,(mb,cpu);print('PASS services, own MiB',mb,'percent of a core',cpu,flush=True)
write(h,'windows');time.sleep(.3);post(h,0x100,0x28);click(h,60,23);time.sleep(.6);end(p,h)
# One app of Aether plays a sound and so holds its file. The page finds it and closes it.
held=root/'Giữ';held.mkdir();shutil.copy(files/'Tiếng.wav',held/'Tiếng.wav')
for i in range(300):(held/f'{i}.txt').write_text('x')
player,ph,_=start('play',held/'Tiếng.wav');time.sleep(1)
p,h,_=start('tasks',held);time.sleep(1.8);im=picture_of(h,'tasks-held');k=u.GetDpiForWindow(h)/96
click(h,im.width/k-58,149);assert player.wait(8)==0;time.sleep(1.4);picture_of(h,'tasks-free')
end(p,h);shutil.rmtree(held);print('PASS whoever holds a file is found and closed',flush=True)

# A folder that something of Windows asks the shell to show, while no shell runs.
t=time.perf_counter();p=subprocess.Popen([exe.with_name('Aether Bar.exe'),f'--folder={files}'],env=env,**quiet);mine.append(p)
def shown():
    h=None
    while h:=u.FindWindowExW(None,h,'AetherApp',None):
        n=w.DWORD();u.GetWindowThreadProcessId(h,c.byref(n));q=psutil.Process(n.value)
        if u.IsWindowVisible(h) and Path(q.exe()).samefile(exe) and str(files) in q.cmdline():return h,q
h,q=wait(shown,what='the folder');print('PASS a folder without the shell, ms',round((time.perf_counter()-t)*1000),flush=True)
post(h,0x10);q.wait(8);assert p.wait(8)==0

print('PASS apps',flush=True)
