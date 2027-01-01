"""Count resident pages by module in the two test processes only. No memory trimming."""
import csv
import ctypes as c
import ctypes.wintypes as w
import os
from pathlib import Path
from collections import Counter

k=c.WinDLL('kernel32',use_last_error=True)
k.OpenProcess.argtypes=[w.DWORD,w.BOOL,w.DWORD]
k.OpenProcess.restype=w.HANDLE
k.CloseHandle.argtypes=[w.HANDLE]
k.K32QueryWorkingSet.argtypes=[w.HANDLE,c.c_void_p,w.DWORD]
k.K32GetMappedFileNameW.argtypes=[w.HANDLE,c.c_void_p,w.LPWSTR,w.DWORD]
def measure(stage,host,child):
    assert host.ppid()==os.getpid() and child.ppid()==host.pid
    out=Path(os.environ["AETHER_RESULTS"])/"resident.csv"
    if stage=="start":out.write_text('stage,process,module,resident_kib,private_kib\n')
    with out.open('a',newline='',encoding='utf-8') as f:
        writer=csv.writer(f)
        for proc in (host,child):
            name=proc.name()
            assert name in ('Aether Shell.exe','Aether Bar.exe')
            handle=k.OpenProcess(0x410,False,proc.pid)
            if not handle:raise c.WinError(c.get_last_error())
            try:
                pages=(c.c_size_t*131072)()
                if not k.K32QueryWorkingSet(handle,pages,c.sizeof(pages)):raise c.WinError(c.get_last_error())
                modules=Counter()
                private=Counter()
                path=c.create_unicode_buffer(1024)
                prev=0
                for descriptor in sorted(pages[1:pages[0]+1]):
                    base=descriptor & ~4095
                    if base!=prev+4096 or base%65536==0:
                        label=Path(path.value).name if k.K32GetMappedFileNameW(handle,base,path,1024) else "(anonymous)"
                    if label.startswith("~FontCache-S-"):label="~FontCache-user.dat"
                    prev=base
                    modules[label]+=4
                    if not descriptor & 0x100:private[label]+=4
                for label,size in modules.most_common():
                    writer.writerow([stage,name,label,size,private[label]])
                print(stage,name,'WS MiB',round(sum(modules.values())/1024,2),'private MiB',round(sum(private.values())/1024,2),flush=True)
            finally:k.CloseHandle(handle)
