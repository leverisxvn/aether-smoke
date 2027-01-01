"""Cold-start installed browsers with disposable profiles. Requires Playwright, psutil, Rust."""
import os,sys,subprocess as sp,ctypes,tempfile,time,uuid,winreg,json,threading,shutil,csv,statistics,importlib.util
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
import psutil
from playwright.sync_api import sync_playwright
import cold_picker
dest=Path('results/events')
dest.mkdir(exist_ok=True,parents=True)
exe=Path(sys.argv[1]).resolve(strict=True)
edge=exe.name.lower()=='msedge.exe'
assert edge or exe.name.lower()=='chrome.exe'
label='edge' if edge else 'chrome'
sys.argv=[sys.argv[0],str(dest)]
spec=importlib.util.spec_from_file_location('ui',Path(__file__).with_name('session-test.py'))
ui=importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)
extid='pbfnfeoencmodlmlmddolegmgaidmdjp'
name='app.aether.cold_'+uuid.uuid4().hex
bridge=Path("out/cold/aether-bridge.exe").resolve()
class Fixture(BaseHTTPRequestHandler):
 def do_GET(self):
  self.send_response(200);self.send_header('Content-Type','text/html');self.end_headers()
  self.wfile.write(b'<title>Aether test</title>Local page')
 def log_message(self,*args):pass
server=ThreadingHTTPServer(('127.0.0.1',0),Fixture)
threading.Thread(target=server.serve_forever,daemon=True).start()
url=f'http://127.0.0.1:{server.server_port}/'
def until(fn,timeout=12):
 end=time.monotonic()+timeout
 while time.monotonic()<end:
  ui.pump(.06)
  if v:=fn():return v
 raise TimeoutError(fn)
def processes():
 result=[]
 for p in psutil.process_iter(['name','cmdline']):
  if p.info['name'] and p.info['name'].lower()==exe.name.lower() and any(str(data).lower() in a.lower() for a in p.info['cmdline'] or []):result.append(p)
 return result
def bridges():
 return [p for p in psutil.process_iter(['name','cmdline']) if p.info['name']=='aether-bridge.exe' and str(host) in ' '.join(p.info['cmdline'] or [])]
def prepare(pw):
 def open_profile(profile):
  return pw.chromium.launch_persistent_context(str(data),executable_path=str(exe),headless=False,args=['--profile-directory='+profile,'--disable-background-networking','--disable-background-mode'],env={**os.environ,'LOCALAPPDATA':str(root)},ignore_default_args=['--disable-extensions'])
 with open_profile('Default') as ctx:
  assert not any(extid in w.url for w in ctx.service_workers)
 with open_profile('Profile 2') as ctx:
  cold_picker.install(ctx,edge,ext)
  t=ctx.new_page()
  t.goto(f'chrome-extension://{extid}/tabs.html')
  t.evaluate("""async base=>{
  const add=name=>chrome.tabs.create({url:base+name,active:false});
  const a=await add('a'), b=await add('b'), c=await add('b');
  await chrome.tabs.update(a.id,{pinned:true,active:true});
  await chrome.tabs.update(c.id,{muted:true});
  const id=await chrome.tabs.group({tabIds:[b.id,c.id]});
  await chrome.tabGroups.update(id,{color:'blue',title:'Aether test',collapsed:true});
  await chrome.windows.create({url:base+'c',focused:false});
  }""",url)
  t.wait_for_timeout(850)
  s=t.evaluate("chrome.runtime.sendMessage({op:'bind',profile:'Profile 2',desk:1})")
  print('bind',s,flush=True)
  assert s['count']==4 and s['windows']==2 and s['route']['browser']==label
  t.wait_for_timeout(1400)
  pids=ctx.browser.new_browser_cdp_session().send('SystemInfo.getProcessInfo')['processInfo']
  before=[psutil.Process(x['id']) for x in pids if psutil.pid_exists(x['id'])]
  before.extend(p for p in psutil.process_iter(['name']) if p.info['name']=='aether-bridge.exe' and p.ppid() in [x['id'] for x in pids])
 until(lambda:not processes() and not any(p.is_running() for p in before))
 print('PASS all fixture PIDs exited:',len(before),flush=True)
def identify(worker,cdp):
 def cpu():
  return {p['id']:p['cpuTime'] for p in cdp.send('SystemInfo.getProcessInfo')['processInfo'] if p['type']=='renderer'}
 def fingerprint():
  old=cpu()
  worker.evaluate("()=>{let t=performance.now();while(performance.now()-t<270){} }")
  diff=sorted([(v-old[k],k) for k,v in cpu().items() if k in old],reverse=True)
  print('worker renderer CPU fingerprint',diff[:2],flush=True)
  if diff[0][0]>.12 and diff[0][0]>diff[1][0]*2:
   return diff[0][1]
 pid=None
 for _ in range(8):
  match=fingerprint()
  if match and pid==match:return psutil.Process(pid)
  pid=match
  ui.pump(.5)
 raise AssertionError("Worker renderer not isolated")
def check(worker,color='blue'):
 result=worker.evaluate("""async base=>{
 let wins=await chrome.windows.getAll({populate:true});
 return [wins.map(w=>w.tabs.filter(t=>t.url.startsWith(base)).map(t=>[t.url.slice(-1),t.pinned,t.active,t.mutedInfo.muted,t.groupId>=0])).filter(x=>x.length),
 (await chrome.tabGroups.query({})).map(g=>[g.title,g.color,g.collapsed]),(await chrome.storage.local.get('route')).route.profile]
 }""",url)
 print('restored',result,flush=True)
 assert sorted(result[0],key=len)==[[['c',False,True,False,False]],[['a',True,True,False,False],['b',False,False,False,True],['b',False,False,True,True]]]
 assert result[1]==[['Aether test',color,True]] and result[2]=='Profile 2'
def observe():
 while not stop.is_set():
  bar=psutil.Process(ui.app.pid)
  sample={bar.pid:bar.memory_info().rss/2**20}
  for proc in bar.children(recursive=True):
   try: sample[proc.pid]=proc.memory_info().rss/2**20
   except psutil.Error:pass
  history.append((time.monotonic(),sample))
  for proc in psutil.process_iter(['name']):
   if proc.info['name']=='aether-bridge.exe':
    try:
     if Path(proc.exe()).samefile(bridge):
      records.append((time.monotonic(),proc.pid,proc.memory_info().rss/2**20))
    except (OSError,psutil.Error):pass
  stop.wait(.035)
def bench(b):
 cdp=b.new_browser_cdp_session()
 ctx=b.contexts[0]
 t=ctx.pages[0]
 t.wait_for_timeout(4500)
 print('wake status',[(pg.url[:60] if pg.url.startswith('chrome-extension') else pg.url.split(':')[0]) for pg in ctx.pages],len(ctx.service_workers),flush=True)
 worker=next(w for w in ctx.service_workers if extid in w.url)
 check(worker)
 t.wait_for_timeout(1200)
 wr=identify(worker,cdp)
 main=psutil.Process(next(x['id'] for x in cdp.send('SystemInfo.getProcessInfo')['processInfo'] if x['type']=='browser'))
 bar=psutil.Process(ui.app.pid)
 print('identification',bar.pid,wr.pid,main.pid,flush=True)
 assert not any('aether-' in pg.url for pg in ctx.pages)
 assert records, 'Bridge not detected'
 pid=records[0][1]
 with (dest/(label+'-restore.csv')).open('w',newline='') as f:
  out=csv.writer(f);out.writerow(['s','bar','bridge','renderer','total_ws'])
  peaks=[]
  for ts,m in list(history):
   if wr.pid not in m:continue
   values=[m.get(k,0) for k in (bar.pid,pid,wr.pid)]
   if values[1]: peaks.append(sum(values))
   out.writerow([round(ts-starttime,3),*values,sum(values)])
  print('simultaneous samples',len(peaks),'max',max(peaks,default=None),flush=True)
 print('bridge peak WS',max(x[2] for x in records),flush=True)
 ui.post(0x100,27);ui.pump(.3);ui.post(0x100,27);ui.pump(1)
 rows=[]
 def sample(phase):
  assert not any(x.name()=='aether-bridge.exe' for x in main.children(recursive=True))
  row={'phase':phase,'elapsed':round(time.monotonic()-starttime,2)}
  for key,p in [('bar',bar),('renderer',wr)]:
   if not p.is_running():
    assert key=='renderer' and phase=='sleep'
    row[key+'_ws']=row[key+'_uss']=0;continue
   m=p.memory_full_info()
   row[key+'_ws']=m.rss/2**20;row[key+'_uss']=m.uss/2**20
  for key in ['ws','uss']:row['total_'+key]=row['bar_'+key]+row['renderer_'+key]
  rows.append(row)
 for i in range(12):
  if i%4==0:
   ui.click(436,419,.07);ui.type_query('ws: 1')
   worker.evaluate("async color=>chrome.tabGroups.update((await chrome.tabGroups.query({}))[0].id,{color})",'red' if i%8==0 else 'blue')
  if i%4==2:ui.click(100,419,.08)
  ui.pump(.35);sample('active')
 ui.post(0x100,27);ui.pump(.35);ui.post(0x100,27)
 # Detach automation before checking whether the browser actually releases the renderer.
 b.close()
 assert main.is_running()
 until(lambda:not wr.is_running(),72)
 print('renderer exited at',round(time.monotonic()-starttime,2),flush=True)
 for i in range(16):
  ui.pump(.35);sample('sleep')
 assert main.is_running()
 print('Bridge PIDs',len(set(x[1] for x in records)),flush=True)
 for phase in ('active','sleep'):
  print(phase,{k:[round(f(r[k] for r in rows if r['phase']==phase),2) for f in [statistics.median,max]] for k in rows[0] if k not in ('phase','elapsed')},flush=True)
 with (dest/(label+'.csv')).open('w',newline='') as f:
  writer=csv.DictWriter(f,fieldnames=list(rows[0]));writer.writeheader();writer.writerows(rows)
def run(pw):
 global starttime,records,stop,history
 ui.make([0,1])
 os.environ['AETHER_COLD_EXE']=str(exe)
 os.environ['AETHER_SESSION_EXE']=str(Path('out/cold/fixture-bar.exe').resolve(strict=True))
 ui.launch(str(root))
 ui.click(489,419,.65);ui.type_query(ui.prefix);ui.click(42,159);ui.click(236,159);ui.click(332,46,.5)
 assert (desk/'desk-1-v1.json').exists()
 ui.shutdown()
 prepare(pw)
 print('storage:',(data/'Profile 2/Local Extension Settings'/extid).is_dir(),flush=True)
 ui.launch(str(root))
 ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4)
 assert not processes()
 portfile=data/'DevToolsActivePort'
 portfile.unlink(missing_ok=True)
 history=[];records=[];stop=threading.Event();threading.Thread(target=observe,daemon=True).start()
 starttime=start=time.monotonic();ui.post(0x100,13)
 ui.pump(.6)
 print('queue',[x.suffix for x in desk.iterdir()],flush=True)
 until(portfile.exists,10)
 port=portfile.read_text().splitlines()[0]
 b=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
 cdp=b.new_browser_cdp_session()
 try:
  print('cold browser',b.version,'connected after',round(time.monotonic()-start,2),flush=True)
  bench(b)
  before=len(records)
  ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4);ui.post(0x100,13)
  ui.pump(3)
  b=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
  cdp=b.new_browser_cdp_session()
  ctx=b.contexts[0];ctx.pages[0].wait_for_timeout(500)
  check(next(w for w in ctx.service_workers if extid in w.url),'red')
  assert not any('aether-session/' in pg.url for pg in ctx.pages)
  print('PASS warm reopen after sleep, recorded bridge samples',len(records)-before,flush=True)
 finally:
  stop.set()
  if not b.is_connected():
   b=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port);cdp=b.new_browser_cdp_session()
  try:cdp.send('Browser.close')
  except Exception:pass
  b.close()
  until(lambda:not processes())
with tempfile.TemporaryDirectory(prefix='AetherCold-') as d:
 root=Path(d)
 vendor='Microsoft/Edge' if edge else 'Google/Chrome'
 data=root/vendor/'User Data';desk=root/'AetherSmoke/workspaces'
 ext=root/'extension';shutil.copytree('tools/aether-tabs',ext)
 js=ext/'sessions.js';js.write_text(js.read_text(encoding='utf8').replace('app.aether.sessions',name),encoding='utf8')
 host=root/'host.json'
 host.write_text(json.dumps(dict(name=name,description='temporary fixture',type='stdio',path=str(bridge),allowed_origins=[f'chrome-extension://{extid}/'])))
 key='Software\\'+vendor.replace('/','\\')+'\\NativeMessagingHosts\\'+name
 with winreg.CreateKey(winreg.HKEY_CURRENT_USER,key) as k:winreg.SetValueEx(k,'',0,winreg.REG_SZ,str(host))
 try:
  with sync_playwright() as pw:run(pw)
 finally:
  ui.shutdown();ui.close_windows();winreg.DeleteKey(winreg.HKEY_CURRENT_USER,key)
  for p in processes():
   try:p.terminate()
   except psutil.Error:pass
  time.sleep(.8)




