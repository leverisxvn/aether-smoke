"""Aether without a mouse: a real client of UI Automation, the keyboard, and fingers.
Part of replacement-test. Only looks and pages are pressed, nothing of this computer."""
import json,os,shutil,subprocess,time
from pathlib import Path

class Reader:
    def __init__(self):
        ps=shutil.which('powershell.exe')
        self.p=subprocess.Popen([ps,'-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',str(Path(__file__).with_name('reader.ps1'))],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,encoding='utf8',creationflags=0x08000000)
        assert self.p.stdout.readline().strip().endswith('ready')
    def ask(self,*words):
        self.p.stdin.write('\t'.join(map(str,words))+'\n');self.p.stdin.flush()
        out=json.loads(self.p.stdout.readline());assert 'error' not in out,(words,out)
        return out
    def close(self):self.p.stdin.close();self.p.wait(10)

def pulls(u,desk,child,post,portal,wait,closed,cloud,folder,pill):
    """A panel is pulled out of the strip, and pushed back into it."""
    from window_shot import stack
    x,y=pill
    def hand(h,m,x,y,down=1):post(h,m,down,(int(y)&0xffff)<<16|int(x)&0xffff);time.sleep(.012)
    def open_():
        import ctypes as c;win=None
        while win:=u.FindWindowExW(None,win,'AetherPortal',None):
            if u.IsWindowVisible(win):return win
    def up(to,steps=16):
        hand(desk,0x201,x,y)
        for i in range(1,steps+1):hand(desk,0x200,x,y-to*i/steps)
    # Half of the way: smoke that has not made up its mind. Then the hand lets go.
    up(105);h=portal('Usage');time.sleep(.45);stack([(desk,None),cloud(h)],folder/'pull.png')
    hand(desk,0x202,x,y-60,0);closed()
    up(60);portal('Usage');time.sleep(.3);hand(desk,0x202,x,y-60,0);closed()
    up(230);h=portal('Usage');time.sleep(.3);hand(desk,0x202,x,y-230,0);time.sleep(.8);assert open_()==h
    # A throw is enough, wherever it ends.
    import ctypes.wintypes as w,ctypes as c
    rc=w.RECT();u.GetClientRect(h,c.byref(rc));a,b=rc.right//2,rc.bottom-60
    def push(to,steps):
        hand(h,0x201,a,b)
        for i in range(1,steps+1):hand(h,0x200,a,b+to*i/steps)
    push(60,16);time.sleep(.3);hand(h,0x202,a,b+60,0);time.sleep(.5);assert open_()==h
    push(190,16);time.sleep(.2);hand(h,0x202,a,b+190,0);closed()
    up(70,4);hand(desk,0x202,x,y-70,0);h=portal('Usage');time.sleep(.6);assert open_()==h
    post(h,0x100,27);closed()
    # In great haste, and never let go outside.
    for n in range(6):
        up(40+n*40,3);hand(desk,0x202,x,y-20*n,0)
    time.sleep(.6)
    for _ in range(3):
        if h:=open_():post(h,0x100,27);time.sleep(.3)
    closed();assert child.is_running()
    print('PASS a panel pulled out of the strip, let go, thrown, and pushed back',flush=True)

def play(u,desk,bar,child,post,portal,wait,closed,size,settings,cloud):
    from window_shot import stack
    folder=Path(os.environ['AETHER_RESULTS']);log=[]
    before=child.memory_full_info().uss/2**20
    r=Reader()
    def parts(h):
        out=r.ask('list',h);log.append((out['title'],round(out['ms'])))
        assert out['parts'],out
        for p in out['parts']:assert any(c.isalnum() for c in p['name']),p
        return out['title'],{p['name']:p for p in out['parts']},out['parts']
    def pick(h,name):
        return next(p for n,p in parts(h)[1].items() if n==name or n.startswith(name+','))
    try:
        title,names,every=parts(desk)
        assert title=='Dải Aether' and {'Tệp','Điều khiển','Hôm nay'}<={n.split(',')[0] for n in names},(title,list(names))
        for p in every:
            x,y,a,b=p['box'];assert a>0 and b>0 and 0<=y<=size.bottom,p
        print('PASS the strip in words:',len(every),'parts',flush=True)
        # A panel opens from the strip, its pages turn, a switch switches.
        r.ask('press',desk,'Điều khiển');h=portal('Tray')
        assert parts(h)[0]=='Điều khiển'
        r.ask('press',h,'Diện mạo');wait(lambda:'Dock nhỏ' in parts(h)[1])
        old=pick(h,'Dock nhỏ')['on'];r.ask('press',h,'Dock nhỏ')
        wait(lambda:pick(h,'Dock nhỏ')['on']!=old)
        assert json.loads(settings.read_text())['compact']!=old
        r.ask('press',h,'Dock nhỏ');wait(lambda:pick(h,'Dock nhỏ')['on']==old)
        r.ask('press',h,'Trở lại');wait(lambda:'Âm lượng' in {n.split(',')[0] for n in parts(h)[1]})
        r.ask('focus',h,'Diện mạo');wait(lambda:pick(h,'Diện mạo')['focus'])
        post(h,0x100,27);closed()
        print('PASS a page, a switch and the focus from a reader',flush=True)
        # What is typed comes from the reader too.
        post(bar,0x802a,17);h=portal('Start')
        edit=wait(lambda:next((p for p in parts(h)[2] if p['kind']=='Edit'),None))
        r.ask('write',h,edit['name'],'12*12');wait(lambda:any('144' in n for n in parts(h)[1]))
        for _ in range(2):post(h,0x100,27);time.sleep(.25)
        closed();print('PASS a reader writes, and hears what was found',flush=True)
        # Only keys: into the strip, along it, open, back.
        post(bar,0x802a,65);wait(lambda:any(p['focus'] for p in parts(desk)[2]));seen=[]
        for _ in range(len(every)+1):
            now=[p['name'] for p in parts(desk)[2] if p['focus']];assert len(now)==1,now
            seen+=now;post(desk,0x100,39);time.sleep(.04)
        assert set(seen)==set(parts(desk)[1]),(set(parts(desk)[1])-set(seen))
        time.sleep(.6);stack([(desk,None)],folder/'keys.png')
        while [p['name'].split(',')[0] for p in parts(desk)[2] if p['focus']]!=['Tệp']:post(desk,0x100,39);time.sleep(.04)
        post(desk,0x100,13);h=portal('Files');time.sleep(.6)
        post(h,0x100,27);closed()
        post(bar,0x802a,65);wait(lambda:any(p['focus'] for p in parts(desk)[2]))
        post(desk,0x100,27);wait(lambda:not any(p['focus'] for p in parts(desk)[2]))
        assert child.is_running() and u.IsWindowVisible(desk)
        print('PASS the strip with keys alone; Esc only leaves the strip',flush=True)
    finally:r.close()
    print('ms per look',log[0],'most',max(log,key=lambda e:e[1]),'of',len(log),flush=True)
    # Fingers. Windows lets nobody post what a digitizer says, so these are words of the test.
    down,move,up=0x8000+74,0x8000+75,0x8000+76;n=[7]
    def spot(p):return int(p['box'][0]+p['box'][2]/2),int(p['box'][1]+p['box'][3]/2)
    def finger(h,way):
        n[0]+=1
        for i,(x,y) in enumerate(way):
            post(h,down if not i else move,n[0],(y&0xffff)<<16|x&0xffff);time.sleep(.012)
        post(h,up,n[0],(way[-1][1]&0xffff)<<16|way[-1][0]&0xffff)
    r=Reader()
    try:
        pill=spot(next(p for p in parts(desk)[2] if 'Hạn mức AI' in p['name']+p['hint'] or 'Codex' in p['name']))
        finger(desk,[spot(pick(desk,'Điều khiển'))]);h=portal('Tray');time.sleep(.5)
        finger(h,[spot(pick(h,'Diện mạo'))]);wait(lambda:'Dock nhỏ' in parts(h)[1])
        x,y=spot(pick(h,'Dock nhỏ'));old=pick(h,'Dock nhỏ')['on']
        finger(h,[(x+i*12,y) for i in range(12)])
        wait(lambda:'Âm lượng' in {n.split(',')[0] for n in parts(h)[1]})
        assert json.loads(settings.read_text())['compact']==old
        x,y=spot(pick(h,'Hiệu năng'));finger(h,[(x,y+i*12) for i in range(12)]);closed()
        finger(desk,[spot(pick(desk,'Điều khiển'))]);h=portal('Tray');post(h,0x100,27);closed()
        print('PASS fingers: a tap presses, a push goes back, a push down puts the panel away',flush=True)
    finally:r.close()
    pulls(u,desk,child,post,portal,wait,closed,cloud,folder,pill)
    time.sleep(1)
    print('USS MiB before and after a reader',round(before,1),round(child.memory_full_info().uss/2**20,1),flush=True)
