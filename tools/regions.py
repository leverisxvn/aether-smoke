"""What a process keeps for itself in memory, by reservation. `regions.py <pid>`"""
import ctypes as c,ctypes.wintypes as w,sys
k=c.WinDLL('kernel32',use_last_error=True)
class Info(c.Structure):
    _fields_=[('base',c.c_uint64),('root',c.c_uint64),('first',w.DWORD),('part',w.DWORD),
              ('size',c.c_uint64),('state',w.DWORD),('protect',w.DWORD),('type',w.DWORD),('_',w.DWORD)]
class Page(c.Structure):
    _fields_=[('at',c.c_uint64),('flags',c.c_uint64)]
k.OpenProcess.restype=w.HANDLE
k.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD]
k.VirtualQueryEx.argtypes=[w.HANDLE,c.c_uint64,c.POINTER(Info),c.c_size_t]
k.VirtualQueryEx.restype=c.c_size_t
k.K32QueryWorkingSetEx.argtypes=[w.HANDLE,c.c_void_p,w.DWORD]
k.CloseHandle.argtypes=[w.HANDLE]
def regions(pid):
    """(type, root) -> [committed, private and in memory], in bytes"""
    h=k.OpenProcess(0x410,False,pid)
    assert h,c.WinError(c.get_last_error())
    out={}
    try:
        at,info=0,Info()
        while k.VirtualQueryEx(h,at,c.byref(info),c.sizeof(info)):
            if info.state==0x1000:
                n=info.size>>12
                pages=(Page*n)()
                for i in range(n):pages[i].at=info.base+(i<<12)
                k.K32QueryWorkingSetEx(h,pages,c.sizeof(pages))
                here=sum(4096 for p in pages if p.flags&1 and not p.flags>>15&1)
                kind={0x20000:'private',0x40000:'mapped',0x1000000:'image'}.get(info.type,'?')
                v=out.setdefault((kind,info.root),[0,0])
                v[0]+=info.size;v[1]+=here
            at=info.base+info.size
    finally:k.CloseHandle(h)
    return out
def show(pid,least=600<<10):
    r=regions(pid)
    for kind in ('private','mapped','image'):
        mine=[(v,a) for (t,a),v in r.items() if t==kind]
        total=[sum(v[i] for v,_ in mine)/2**20 for i in (0,1)]
        big=sorted((round(v[1]/2**20,1) for v,_ in mine if v[1]>=least),reverse=True)
        print(f'regions {kind}: committed {total[0]:.1f} here {total[1]:.1f} MiB in {len(mine)}, large {big}',flush=True)
        held=sorted((round(v[0]/2**20,1) for v,_ in mine if v[0]>=least),reverse=True)
        print(f'  committed {held}',flush=True)
if __name__=='__main__':show(int(sys.argv[1]))
