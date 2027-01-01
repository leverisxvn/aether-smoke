"""The light is carried, sent home, and a dragged window stirs the smoke. Part of replacement-test."""
import ctypes as c,ctypes.wintypes as w,json,math,time

def play(u,desk,size,scale,child,frames,post,wait,cfg,folder):
    from window_shot import grab
    wide,high=size.right,size.bottom
    x0,y0,r=.655,.415,.25
    def at(x,y):return int(x*wide)+(int(y*high)<<16)
    def look(name):
        image,ok=grab(desk);assert ok,'no picture'
        image=image.convert('L');image.save(folder/(name+'.png'));return image
    def edge(image,x,y):
        """The brightest of the edge of the light, on its upper left side."""
        best=[]
        for d in range(100,150,2):
            a=math.radians(d)
            px=lambda k:(int(x*wide+math.cos(a)*r*high*k),int(y*high-math.sin(a)*r*high*k))
            best.append(max(image.getpixel(px(1+i/400)) for i in range(-6,10)))
        return sorted(best)[len(best)//2]
    def saved():return (json.loads(cfg.read_text()) if cfg.exists() else {}).get('light',[[0,0]]*5)[0]
    def drag(a,b,steps=30):
        post(desk,513,1,at(*a))
        for i in range(1,steps+1):
            post(desk,512,1,at(a[0]+(b[0]-a[0])*i/steps,a[1]+(b[1]-a[1])*i/steps));time.sleep(.016)
        time.sleep(.5);post(desk,514,0,at(*b))
    time.sleep(3.5) # the first light is over
    before=edge(look('light-home'),x0,y0)
    assert before>170,before
    drag((x0,y0),(x0-.28,y0+.12));wait(lambda:saved()!=[0,0]);time.sleep(1.2)
    to=[v/1e4 for v in saved()];print('the light is kept at',to,flush=True)
    assert abs(to[0]+.28)<.04 and abs(to[1]-.12)<.04,to
    moved=look('light-moved');there=edge(moved,x0+to[0],y0+to[1]);left=edge(moved,x0,y0)
    assert there>170 and left<90,(there,left)
    print('PASS the light was carried: edge',before,'there',there,'and no longer here',left,flush=True)
    # A click on it moves nothing, two bring it home.
    here=at(x0+to[0],y0+to[1])
    post(desk,513,1,here);post(desk,514,0,here);time.sleep(1.2);assert saved()==[round(v*1e4) for v in to]
    for _ in range(2):post(desk,513,1,here);time.sleep(.05);post(desk,514,0,here);time.sleep(.05)
    wait(lambda:saved()==[0,0]);time.sleep(1.5)
    assert edge(look('light-back'),x0,y0)>170
    print('PASS two clicks send it home',flush=True)
    # A window of another program, which says that it is dragged as every window does.
    u.CreateWindowExW.restype=w.HWND
    u.CreateWindowExW.argtypes=[w.DWORD,w.LPCWSTR,w.LPCWSTR,w.DWORD,*[c.c_int]*4,w.HWND,w.HANDLE,w.HANDLE,c.c_void_p]
    u.NotifyWinEvent.argtypes=[w.DWORD,w.HWND,w.LONG,w.LONG]
    u.SetWindowPos.argtypes=[w.HWND,w.HWND,c.c_int,c.c_int,c.c_int,c.c_int,w.UINT]
    win=u.CreateWindowExW(0x80,'Static','Dragged',0x90000000,0,int(high*.45),int(wide*.3),int(high*.35),None,None,None,None)
    assert win
    try:
        calm=look('tow-before')
        u.NotifyWinEvent(0xA,win,0,0);n,t=frames(),time.perf_counter()
        for i in range(90):
            u.SetWindowPos(win,None,int(wide*.55*i/90),int(high*(.45+.05*math.sin(i/9))),0,0,0x15)
            message=w.MSG()
            while u.PeekMessageW(c.byref(message),None,0,0,1):u.DispatchMessageW(c.byref(message))
            time.sleep(.012)
        rate=(frames()-n)/(time.perf_counter()-t)
        stirred=look('tow-after');u.NotifyWinEvent(0xB,win,0,0)
        box=(0,int(high*.55),int(wide*.7),int(high*.9))
        a,b=calm.crop(box).tobytes(),stirred.crop(box).tobytes()
        moved=sum(abs(p-q) for p,q in zip(a[::7],b[::7]))/len(a[::7])
        assert rate>40 and moved>4,(rate,moved)
        print('PASS a dragged window stirs the smoke:',round(rate),'pictures a second, changed by',round(moved,1),flush=True)
    finally:u.DestroyWindow(win)
    assert child.is_running()
