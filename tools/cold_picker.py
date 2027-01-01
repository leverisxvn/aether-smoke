import ctypes as ct,ctypes.wintypes as w,time,tempfile,sys
from pathlib import Path
from playwright.sync_api import sync_playwright
u=ct.WinDLL('user32')
callback=ct.WINFUNCTYPE(w.BOOL,w.HWND,w.LPARAM)
def children(parent,pid):
 out=[]
 @callback
 def each(h,_):
  proc=w.DWORD();u.GetWindowThreadProcessId(h,ct.byref(proc))
  if proc.value in pid and u.IsWindowVisible(h):
   b=ct.create_unicode_buffer(128);u.GetClassNameW(h,b,128)
   out.append((h,b.value,u.GetDlgCtrlID(h)))
  return True
 u.EnumChildWindows(parent,each,0)
 return out
def install(c,e,path):
 t=c.new_page();t.goto(('edge' if e else 'chrome')+'://extensions/');t.wait_for_timeout(800)
 d=c.browser.new_browser_cdp_session()
 pid=next(x['id'] for x in d.send('SystemInfo.getProcessInfo')['processInfo'] if x['type']=='browser')
 t.locator('#dev-switch:visible' if e else '#devMode:visible').first.click(timeout=3000)
 t.wait_for_timeout(400)
 t.get_by_text('Load unpacked',exact=True).filter(visible=True).first.click(timeout=3000,no_wait_after=True)
 for n in range(40):
  t.wait_for_timeout(120)
  pids=[x['id'] for x in d.send('SystemInfo.getProcessInfo')['processInfo']]
  dlgs=[h for h,cl,_ in children(None,pids) if cl=='#32770']
  if not dlgs:continue
  h=dlgs[0]
  els=children(h,pids)
  edits=[x for x,cl,_ in els if cl=='Edit']
  ok=[x for x,cl,num in els if cl=='Button' and num==1]
  if not edits or not ok:continue
  u.SendMessageW(edits[-1],12,0,str(path.resolve()))
  u.PostMessageW(ok[0],0xf5,0,0)
  break
 t.wait_for_timeout(1500)
 t.close()
