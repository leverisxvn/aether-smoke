"""Cold-start installed browsers with disposable profiles. Requires Playwright, psutil, Rust."""
import os,sys,tempfile,time,uuid,winreg,json,threading,shutil,csv,statistics,importlib.util
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
import psutil
from playwright.sync_api import sync_playwright
import cold_picker
stress='--edge-load' in sys.argv
cancel_save='--cancel' in sys.argv
release_save=threading.Event()
priority='--priority' in sys.argv or cancel_save
release_auto=threading.Event()
eco='--eco' in sys.argv or stress or priority
drop_count=0
manual='--manual' in sys.argv or eco
cpu_samples={}
extension_pids=set()
bridge_keys=set()
reports=[]
dest=Path('results/edge-load' if stress else 'results/eco' if eco else 'results/manual' if manual else 'results/multi')
dest=Path(os.environ.get('AETHER_RESULTS',dest))
dest.mkdir(exist_ok=True,parents=True)
# Avoid overlapping GUI fixtures contaminating each other's working set samples.
import msvcrt
Path('out/cold').mkdir(exist_ok=True,parents=True)
guard=open('out/cold/benchmark.lock','a+b')
for _ in range(180):
 try:
  msvcrt.locking(guard.fileno(),msvcrt.LK_NBLCK,1)
  break
 except OSError:time.sleep(1)
else:raise TimeoutError('another browser benchmark is still active')
browsers={'chrome':Path(sys.argv[1]).resolve(strict=True),'edge':Path(sys.argv[2]).resolve(strict=True)}
profiles=['Profile 2','Profile 3']
sys.argv=[sys.argv[0],str(dest)]
spec=importlib.util.spec_from_file_location('ui',Path(__file__).with_name('session-test.py'))
ui=importlib.util.module_from_spec(spec)
spec.loader.exec_module(ui)
extid='pbfnfeoencmodlmlmddolegmgaidmdjp'
name='app.aether.cold_'+uuid.uuid4().hex
fixture=Path(os.environ.get('AETHER_FIXTURE_BIN','out/cold'))
bridge=(fixture/'aether-bridge.exe').resolve()
class Fixture(BaseHTTPRequestHandler):
 def do_POST(self):
  data=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
  reports.append((time.monotonic(),data))
  print('received',round(time.monotonic()-starttime,2),data['route']['browser'],data['route']['profile'],data['kind'],data['ok'],flush=True)
  if cancel_save and data['kind']=='save' and not release_save.is_set():
   assert release_save.wait(12),'Cancel never submitted'
  if priority and data['kind']=='auto':
   assert release_auto.wait(12),'F8 never submitted'
  self.send_response(200);self.end_headers()
 def do_GET(self):
  global drop_count
  if stress and self.path=='/drop':
   drop_count+=1
   print('Edge startup attempt',drop_count,flush=True)
   self.send_response(200);self.end_headers()
   self.wfile.write(str(drop_count).encode());return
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
def prepare(pw,profile):
 def open_profile(profile):
  return pw.chromium.launch_persistent_context(str(data),executable_path=str(exe),headless=False,args=['--profile-directory='+profile,'--disable-background-networking','--disable-background-mode'],env={**os.environ,'LOCALAPPDATA':str(root)},ignore_default_args=['--disable-extensions'])
 with open_profile(profile) as ctx:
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
  }""",url+label+profile[-1]+"/")
  t.wait_for_timeout(850)
  s=t.evaluate("profile=>(window.sessionAction||((msg)=>chrome.runtime.sendMessage(msg)))({op:'bind',profile,desk:1})",profile)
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
  if len(diff)>1 and diff[0][0]>.12 and diff[0][0]>diff[1][0]*2:
   return diff[0][1]
 pid=None
 for _ in range(8):
  match=fingerprint()
  if match and pid==match:return psutil.Process(pid)
  pid=match
  ui.pump(.5)
 raise AssertionError("Worker renderer not isolated")
def check(worker,label,color='blue'):
 profile=worker.evaluate("async()=>(await chrome.storage.local.get('route')).route.profile")
 assert profile in profiles
 result=worker.evaluate("""async base=>{
 let wins=await chrome.windows.getAll({populate:true});
 return [wins.map(w=>w.tabs.filter(t=>t.url.startsWith(base)).map(t=>[t.url.slice(-1),t.pinned,t.active,t.mutedInfo.muted,t.groupId>=0])).filter(x=>x.length),
 (await chrome.tabGroups.query({})).map(g=>[g.title,g.color,g.collapsed]),(await chrome.storage.local.get('route')).route.profile]
 }""",url+label+profile[-1]+"/")
 print('restored',result,flush=True)
 assert sorted(result[0],key=len)==[[['c',False,True,False,False]],[['a',True,True,False,False],['b',False,False,False,True],['b',False,False,True,True]]]
 assert result[1]==[['Aether test',color,True]] and result[2]==profile
 return profile
def observe():
 while not stop.is_set():
  bar=psutil.Process(ui.app.pid)
  sample={bar.pid:bar.memory_info().rss/2**20}
  for proc in bar.children(recursive=True):
   try:
    if eco:
     # A PID may belong to a renderer, a Bridge and a different browser
     # process during the same run. Never sum it across process lifetimes.
     key=(proc.pid,proc.create_time())
     if key not in cpu_samples:
      if proc.name().lower()=='aether-bridge.exe' and Path(proc.exe()).samefile(bridge):
       bridge_keys.add(key)
      elif '--extension-process' in proc.cmdline():
       extension_pids.add(key)
      cpu_samples[key]=[]
     if key not in bridge_keys and key not in extension_pids:continue
     rss=proc.memory_info().rss/2**20
     t=proc.cpu_times()
     if not proc.is_running():continue
     sample[key]=rss
     cpu_samples[key].append((time.monotonic(),t.user+t.system))
     if key in bridge_keys:records.append((time.monotonic(),key,rss))
    else:
     sample[proc.pid]=proc.memory_info().rss/2**20
   except (OSError,psutil.Error):pass
  history.append((time.monotonic(),sample))
  if not eco:
   for proc in psutil.process_iter(['name']):
    if proc.info['name']=='aether-bridge.exe':
     try:
      if Path(proc.exe()).samefile(bridge):
       records.append((time.monotonic(),proc.pid,proc.memory_info().rss/2**20))
     except (OSError,psutil.Error):pass
  stop.wait(.009 if eco or time.monotonic()-starttime<6 or time.monotonic()-starttime>40 else .065)
def instrument_eco(ext,js):
 # Test-only page on isolated profiles. No permissions or instrumentation ship.
 manifest=ext/'manifest.json'
 config=json.loads(manifest.read_text(encoding='utf-8-sig'))
 config['host_permissions']=['http://127.0.0.1/*']
 manifest.write_text(json.dumps(config))
 code=js.read_text(encoding='utf8')
 code=code.replace('  try{port.postMessage({id,ok,eco})}',"""
  const observed=await snapshot(),saved=(await local.get('saved')).saved;
  const kind=m.auto?'auto':m.checkpoint?'save':'restore';
  const info={kind,ok,route,observed,saved:saved.pages};
  // Tag this short-lived renderer by consuming one small, bounded CPU pulse.
  if(kind==='restore')await new Promise(r=>setTimeout(r,420));
  const end=performance.now()+240;
  while(performance.now()<end){}
  await fetch('ENDPOINT',{method:'POST',body:JSON.stringify(info)});
  try{port.postMessage({id,ok,eco})}""".replace('ENDPOINT',url+'report'))
 if stress:
  marker='let ok=false;'
  assert code.count(marker)==1
  code=code.replace(marker,marker+"""
  if(route.browser==='edge'&&route.profile==='Profile 2'){
   await new Promise(resolve=>setTimeout(resolve,10500));
  }""")
  (ext/'load.js').write_text('const end=performance.now()+3500;while(performance.now()<end){};postMessage(1);close();')
  code=code.replace(" if(cold){", """
 if(cold&&route.browser==='edge'){
  if(route.profile==='Profile 3'&&await (await fetch('POINT')).text()==='1'){
   await closeSignal();return;
  }
  const load=()=>new Promise((resolve,reject)=>{
   const w=new Worker('load.js');
   w.onmessage=resolve;w.onerror=reject;
  });
  await Promise.all([load(),load(),new Promise(resolve=>setTimeout(resolve,route.profile==='Profile 2'?9200:3600))]);
 }
 if(cold){""".replace('POINT',url+'drop'))
 js.write_text(code,encoding='utf8')

def eco_bench(pw,clients):
 bar=psutil.Process(ui.app.pid)
 def attach():
  for k,d in dirs.items():
   port=(d/'DevToolsActivePort').read_text().splitlines()[0]
   clients[k]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
 def pages(b):return [pg for c in b.contexts for pg in c.pages]
 def invoke(key):
  ui.post(0x100,27);ui.pump(.33);ui.post(0x100,27);ui.pump(.45)
  ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4)
  ts=time.monotonic();ui.post(0x100,key)
  return ts
 def verify(start,kind,letter,phase):
  # Never reuse a previous run's CSV when attribution fails in this run.
  (dest/(phase+'.csv')).unlink(missing_ok=True)
  def got():return [(ts,m) for ts,m in reports if ts>=start and m['kind']==kind]
  until(lambda:len(got())>=4,90 if stress else 65)
  ui.pump(1)
  items=got()
  assert sorted((m['route']['browser'],m['route']['profile']) for _,m in items)==[(k,p) for k in sorted(dirs) for p in profiles]
  renderers=[]
  for ts,m in items:
   assert m['ok']
   r=m['route']
   base=url+r['browser']+r['profile'][-1]+'/'
   for key in ('observed','saved'):
    wins=sorted(m[key],key=lambda w:len(w['tabs']))
    assert [[(t['url'][len(base):],t['pinned'],t['active'],t['muted'],t['group']) for t in w['tabs']] for w in wins]==[[(letter,False,True,False,-1)],[('a',True,True,False,-1),('b',False,False,False,0),('b',False,False,True,0)]],wins
    assert all(t['url'].startswith(base) for w in wins for t in w['tabs'])
    assert wins[1]['labels']==[dict(title='Aether test',color='blue',collapsed=True)]
   if stress:continue
   candidates=[]
   for pid,seq in list(cpu_samples.items()):
    if not seq or seq[-1][0]<ts-.35 or pid not in extension_pids:continue
    samples=[v for t,v in seq if ts-.32<t<ts+.06]
    if len(samples)>1:candidates.append((round(max(samples)-min(samples),3),pid))
   print('extension process fingerprint',sorted(candidates,reverse=True)[:4],flush=True)
   if sum(delta>=.08 for delta,pid in candidates)!=1:
    print('No reliable renderer ID',phase,flush=True)
    continue
   renderers.append(max(candidates)[1])
  if stress:
   assert not list(desk.glob("*.request")) and not list(desk.glob("*.reply"))
   return
  if len(set(renderers))!=4:
   print('Skipping unreliable memory result',phase,flush=True)
   return
  ids={pid for t,pid,_ in records if start<=t<=items[-1][0]+.4}
  if len(ids)!=4:
   print('Skipping incomplete Bridge trace',phase,len(ids),flush=True)
   return
  rows=[]
  for ts,m in list(history):
   if not start<=ts<=items[-1][0]+.55:continue
   vs=[m[bar.pid],sum(m.get(pid,0) for pid in ids),*[m.get(pid,0) for pid in renderers]]
   rows.append([round(ts-start,3),*vs,sum(vs)])
  print('PASS',phase,'peak',max(row[-1] for row in rows),'seconds to last report',round(items[-1][0]-start,2),'bridges',len(ids),flush=True)
  with (dest/(phase+'.csv')).open('w',newline='') as f:
   out=csv.writer(f);out.writerow(['s','bar','bridges','page1','page2','page3','page4','total_ws']);out.writerows(rows)
  assert not list(desk.glob('*.request')) and not list(desk.glob('*.reply'))
 verify(starttime,'restore','c','cold')
 attach()
 if stress:
  assert drop_count==2
  assert len(reports)==4 and all(len(pages(b))==8 for b in clients.values())
  print('PASS delayed Edge, CPU load and unclaimed retry',flush=True)
  return
 ui.pump(2.5)
 started=time.monotonic()
 for k,b in clients.items():
  print('browser',k,b.version,flush=True)
  for pg in pages(b):
   if pg.url.startswith(url) and pg.url.endswith('/c'):pg.goto(pg.url[:-1]+'d')
 if priority:
  # Hold the first Eco acknowledgement until F8 enters the Bar message loop.
  until(lambda:any(m['kind']=='auto' for _,m in reports),30)
  assert len(reports)==5 and reports[-1][1]['ok']
  start=invoke(119)
  ui.pump(.6)
  release_auto.set()
  if cancel_save:
   until(lambda:any(m['kind']=='save' for _,m in reports),15)
   assert reports[-1][1]['ok']
   ui.post(0x100,27)
   ui.pump(.7)
   assert sum(m['kind']=='save' for _,m in reports)==1
   release_save.set()
   ui.pump(1.1)
   assert sum(m['kind']=='save' for _,m in reports)==1
   assert not list(desk.glob('*.reply'))
   print('PASS Esc during claimed F8, single checkpoint, reply drained',flush=True)
   verify(invoke(119),'save','d','save')
   ui.pump(1)
   assert sum(m['kind']=='save' for _,m in reports)==5
   assert not list(desk.glob('*.request')) and not list(desk.glob('*.reply'))
   print('PASS next F8 confirmed all four profiles after cancellation',flush=True)
   return
  verify(start,'save','d','save')
  ui.pump(9)
  assert [m['kind'] for _,m in reports]==['restore']*4+['auto']+['save']*4
  assert not list(desk.glob('*.request')) and not list(desk.glob('*.reply'))
  print('PASS F8 during Eco, one automatic page, four checkpoints, no queued duplicates',flush=True)
  return
 rows=[]
 for i in range(12):
  if i%4==0:ui.click(436,419,.05);ui.type_query('ws: 1')
  if i%4==2:ui.click(100,419,.06)
  for b in clients.values():
   tabs=[pg for pg in pages(b) if pg.url.startswith(url) and pg.url.endswith(('/d','/a'))]
   assert len(tabs)==4
   tabs[i%4].bring_to_front()
   assert not any(extid in t['url'] for t in b.new_browser_cdp_session().send('Target.getTargets')['targetInfos'])
  ui.pump(.08)
  m=bar.memory_full_info()
  rows.append([time.monotonic()-started,m.rss/2**20,m.uss/2**20])
 print('active median/max',statistics.median(r[1] for r in rows),max(r[1] for r in rows),flush=True)
 with (dest/'active.csv').open('w',newline='') as f:
  out=csv.writer(f);out.writerow(['s','total_ws','total_uss']);out.writerows(rows)
 verify(started,'auto','d','auto')
 for b in clients.values():
  try:b.new_browser_cdp_session().send('Browser.close')
  except Exception:pass
  b.close()
 clients.clear()
 ui.pump(3.5)
 for d in dirs.values():(d/'DevToolsActivePort').unlink(missing_ok=True)
 verify(invoke(13),'restore','d','restart')
 attach()
 verify(invoke(119),'save','d','save')
 for b in clients.values():
  for pg in pages(b):
   if pg.url.startswith(url) and pg.url.endswith('/d'):pg.close()
 verify(invoke(13),'restore','d','warm')
 ui.pump(9)
 print('reports total',len(reports),flush=True)
 assert len(reports)==20
 print('PASS Eco cold, autosave, restart, F8, warm',flush=True)

def manual_bench(pw,clients):
 bar=psutil.Process(ui.app.pid)
 def attach():
  for k,d in dirs.items():
   port=(d/'DevToolsActivePort').read_text().splitlines()[0]
   clients[k]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
 def disconnect():
  for b in clients.values():
   try:b.new_browser_cdp_session().send('Browser.close')
   except Exception:pass
   b.close()
  clients.clear()
  ui.pump(1.5)
  for d in dirs.values():(d/'DevToolsActivePort').unlink(missing_ok=True)
 def pages(b):
  return [p for c in b.contexts for p in c.pages]
 def verify(color,phase,origin):
  signals=[]
  print('bridge count',len({pid for t,pid,_ in records if t>=origin}),'queue',[x.suffix for x in desk.iterdir()],flush=True)
  for k,b in clients.items():
   # Flush new page events queued while the Win32 message pump was active.
   b.new_browser_cdp_session().send('Target.getTargets')
   pages(b)[0].wait_for_timeout(200)
   assert not any(extid in w.url for c in b.contexts for w in c.service_workers)
   windows=[p for p in pages(b) if extid in p.url]
   print(k,b.version,phase,'signals',len(windows),flush=True)
   print('ack', [w.evaluate('[window.finished,window.failure]') for w in windows],flush=True)
   assert sorted(check(w,k,color) for w in windows)==profiles
   for w in windows:
    assert w.evaluate("window.finished===true")
    assert w.evaluate("async()=> (await chrome.windows.getCurrent()).state")== 'minimized'
    signals.append((w,b.new_browser_cdp_session()))
  pids=[identify(w,cdp) for w,cdp in signals]
  assert len({p.pid for p in pids})==4
  ids={pid for t,pid,_ in records if t>=origin}
  samples=[]
  for ts,m in list(history):
   if ts<origin or ts>origin+4:continue
   values=[m[bar.pid],sum(m.get(pid,0) for pid in ids),*[m.get(p.pid,0) for p in pids]]
   samples.append([round(ts-origin,3),*values,sum(values)])
  assert all(any(row[i] for row in samples) for i in range(3,7))
  print(phase,'peak',max(r[-1] for r in samples),'bridge IDs',ids,flush=True)
  with (dest/(phase+'.csv')).open('w',newline='') as f:
   out=csv.writer(f);out.writerow(['s','bar','bridges','edge1','edge2','chrome1','chrome2','total_ws']);out.writerows(samples)
  if phase=='cold':
   for w,_ in signals:
    w.evaluate("async()=>chrome.tabGroups.update((await chrome.tabGroups.query({}))[0].id,{color:'red'})")
  closed=time.monotonic()
  for w,_ in signals:w.evaluate("void window.release()")
  until(lambda:all(not p.is_running() for p in pids),12)
  print(phase,'all four renderers exited after release',round(time.monotonic()-closed,3),flush=True)
  for b in clients.values():b.new_browser_cdp_session().send('Target.getTargets')
  assert not any(extid in pg.url for b in clients.values() for pg in pages(b))
 def invoke(key):
  ui.post(0x100,27);ui.pump(.3);ui.post(0x100,27);ui.pump(.4)
  ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4)
  origin=time.monotonic();ui.post(0x100,key);ui.pump(4)
  return origin
 attach()
 verify('blue','cold',starttime)
 rows=[]
 def interact(phase):
  origin=time.monotonic()
  for i in range(12):
   if i%4==0:ui.click(436,419,.07);ui.type_query('ws: 1')
   if i%4==2:ui.click(100,419,.08)
   for b in clients.values():
    tabs=[pg for pg in pages(b) if pg.url.startswith(url) and pg.url.endswith(('a','c'))]
    assert len(tabs)==4
    tabs[i%4].bring_to_front()
    if i%4==1:
     # Navigate an actual tab and return to the saved URL before the next save.
     page=tabs[i%4]
     original=page.url
     page.goto(original+'?interaction=1')
     page.goto(original)
    assert not any(extid in t['url'] for t in b.new_browser_cdp_session().send('Target.getTargets')['targetInfos'])
   ui.pump(.35)
   m=bar.memory_full_info()
   rows.append([phase,round(time.monotonic()-origin,3),m.rss/2**20,m.uss/2**20])
  assert not any(t>=origin for t,_,_ in records)
  print(phase,'active WS median/max',statistics.median(r[2] for r in rows[-12:]),max(r[2] for r in rows[-12:]),flush=True)
 interact('after restore')
 origin=invoke(119)
 verify('red','save',origin)
 disconnect()
 origin=invoke(13)
 attach()
 verify('red','restart',origin)
 # Restore a missing window in each profile with the browsers still open.
 for b in clients.values():
  for pg in pages(b):
   if pg.url.startswith(url) and pg.url.endswith('/c'):pg.close()
 origin=invoke(13)
 verify('red','warm',origin)
 interact('after warm')
 with (dest/'active.csv').open('w',newline='') as f:
  out=csv.writer(f);out.writerow(['phase','s','total_ws','total_uss']);out.writerows(rows)
 print('PASS manual cold, F8, restart and warm',flush=True)

def run(pw):
 global exe,edge,label,data,starttime,records,stop,history
 ui.make([0,1])
 for k,p in browsers.items():os.environ['AETHER_COLD_'+k.upper()]=str(p)
 os.environ['AETHER_SESSION_EXE']=str((fixture/'fixture-bar.exe').resolve(strict=True))
 ui.launch(str(root))
 ui.click(489,419,.65);ui.type_query(ui.prefix);ui.click(42,159);ui.click(236,159);ui.click(332,46,.5)
 assert (desk/'desk-1-v1.json').exists()
 ui.shutdown()
 for label,exe in browsers.items():
  data=dirs[label];edge=label=='edge'
  for profile in profiles:prepare(pw,profile)
  assert not processes()
  (data/'DevToolsActivePort').unlink(missing_ok=True)
 assert len(list(desk.glob('profile-*.json')))==4
 ui.launch(str(root))
 ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4)
 starttime=time.monotonic();history=[];records=[];stop=threading.Event();threading.Thread(target=observe,daemon=True).start()
 starttime=time.monotonic();ui.post(0x100,13)
 ui.pump(7 if eco else 17)
 print('queue',[x.suffix for x in desk.iterdir()],flush=True)
 clients={}
 try:
  if eco:return eco_bench(pw,clients)
  if manual:return manual_bench(pw,clients)
  for k,d in dirs.items():
   port=(d/'DevToolsActivePort').read_text().splitlines()[0]
   b=clients[k]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
   cdp=b.new_browser_cdp_session()
   print(k,b.version,len(b.contexts),[(t['type'],t['url']) for t in cdp.send('Target.getTargets')['targetInfos'] if t['type']=='page' or extid in t['url']],flush=True)
   print('workers',[w.url for c in b.contexts for w in c.service_workers if extid in w.url],flush=True)
  workers={}
  ports={k:(d/'DevToolsActivePort').read_text().splitlines()[0] for k,d in dirs.items()}
  def verify(color):
   for k,b in clients.items():
    ws=[w for c in b.contexts for w in c.service_workers if extid in w.url]
    assert sorted(check(w,k,color) for w in ws)==profiles
    assert len([pg for c in b.contexts for pg in c.pages if pg.url.startswith(url)])==8
    assert not any('wake.html' in pg.url or 'aether-session/' in pg.url for c in b.contexts for pg in c.pages)
    for w in ws:
     state=w.evaluate("chrome.storage.session.get(['probe','ack'])")
     print('wake window',state,flush=True)
     assert state['ack']==(1 if color=='blue' else 2)
     assert state['probe'][2]=='minimized'
    workers[k]=ws
   assert not list(desk.glob('*.request')) and not list(desk.glob('*.reply'))
  verify('blue')
  pids=[identify(w,clients[k].new_browser_cdp_session()) for k,ws in workers.items() for w in ws]
  bar=psutil.Process(ui.app.pid)
  assert len({p.pid for p in pids})==4
  def restore_csv(phase,origin,renderers):
   ids={pid for t,pid,_ in records if t>=origin}
   print(phase,'workers',[p.pid for p in renderers],'bridges',ids,flush=True)
   # Native hosts can exit between two samples. Confirm all four replies via ack.
   rows=[]
   for ts,m in list(history):
    if ts<origin or ts>origin+7:continue
    values=[m[bar.pid],sum(m.get(pid,0) for pid in ids),*[m.get(p.pid,0) for p in renderers]]
    rows.append([round(ts-origin,3),*values,sum(values)])
   assert all(any(row[i] for row in rows) for i in range(3,7))
   print(phase,'peak WS',max(r[-1] for r in rows),flush=True)
   with (dest/(phase+'.csv')).open('w',newline='') as f:
    out=csv.writer(f);out.writerow(['s','bar','bridges','edge1','edge2','chrome1','chrome2','total_ws']);out.writerows(rows)
  restore_csv('cold',starttime,pids)
  rows=[]
  def measure(phase):
   row={'phase':phase,'elapsed':round(time.monotonic()-starttime,2)}
   for key,p in zip(['bar','edge1','edge2','chrome1','chrome2'],[bar,*pids]):
    if not p.is_running():
     assert phase=='bar' and p!=bar
     row[key+'_ws']=row[key+'_uss']=0;continue
    m=p.memory_full_info()
    row[key+'_ws']=m.rss/2**20;row[key+'_uss']=m.uss/2**20
   for key in ['ws','uss']:row['total_'+key]=sum(v for k,v in row.items() if k.endswith('_'+key))
   rows.append(row)
  def interact(phase):
   start=time.monotonic()
   for i in range(12):
    if i%4==0:
     ui.click(436,419,.07);ui.type_query('ws: 1')
     if phase=='groups':
      for ws in workers.values():
       for w in ws:w.evaluate("async color=>chrome.tabGroups.update((await chrome.tabGroups.query({}))[0].id,{color})",'red' if i%8==0 else 'blue')
    if i%4==2:ui.click(100,419,.08)
    ui.pump(.35);measure(phase)
   ui.post(0x100,27);ui.pump(.35);ui.post(0x100,27);ui.pump(.4)
   assert not any(t>=start for t,_,_ in records)
   print(phase,{k:[round(f(r[k] for r in rows if r['phase']==phase),2) for f in [statistics.median,max]] for k in ['bar_ws','total_ws','total_uss']},flush=True)
  interact('groups')
  for b in clients.values():b.close()
  until(lambda:all(not p.is_running() for p in pids),75)
  print('all renderers exited',time.monotonic()-starttime,flush=True)
  interact('bar')
  with (dest/'active.csv').open('w',newline='') as f:
   out=csv.DictWriter(f,fieldnames=list(rows[0]));out.writeheader();out.writerows(rows)
  for k,port in ports.items():
   b=clients[k]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
   assert not any(extid in w.url for c in b.contexts for w in c.service_workers)
   b.close()
  ui.click(436,419,.65);ui.type_query('ws: 1');ui.pump(.4)
  warm=time.monotonic();ui.post(0x100,13);ui.pump(5)
  for k,port in ports.items():clients[k]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+port)
  verify('red')
  restore_csv('warm',warm,[identify(w,clients[k].new_browser_cdp_session()) for k,ws in workers.items() for w in ws])
  print('PASS cold and warm restore',flush=True)
 finally:
  stop.set()
  for key,directory in dirs.items():
   if key in clients:continue
   try:
    port=int((directory/'DevToolsActivePort').read_text().splitlines()[0])
    clients[key]=pw.chromium.connect_over_cdp('http://127.0.0.1:'+str(port),timeout=3000)
   except Exception:pass
  for b in clients.values():
   try:b.new_browser_cdp_session().send('Browser.close')
   except Exception:pass
   b.close()
  ui.pump(1)
with tempfile.TemporaryDirectory(prefix='AetherCold-') as d:
 root=Path(d)
 vendors={'edge':'Microsoft/Edge','chrome':'Google/Chrome'}
 dirs={k:root/v/'User Data' for k,v in vendors.items()}
 desk=root/'AetherSmoke/workspaces'
 ext=root/'extension';shutil.copytree('tools/aether-tabs',ext)
 js=ext/'sessions.js';js.write_text(js.read_text(encoding='utf8').replace('app.aether.sessions',name),encoding='utf8')
 if not manual:js.write_text(js.read_text(encoding='utf8').replace('if(m.done||m.error){', '''if(m.done||m.error){
   if(m.done)await memory.set({ack:((await memory.get('ack')).ack||0)+1});'''),encoding='utf8')
 wake=ext/'wake.js'
 wake.write_text(wake.read_text().replace(' await chrome.runtime.sendMessage', ''' const after=await chrome.windows.getCurrent();
 await chrome.storage.session.set({probe:[win.type,win.state,after.state,document.visibilityState]});
 await chrome.runtime.sendMessage'''))
 if manual:
  import subprocess
  subprocess.run(['pwsh','-NoProfile','-File','tools/Session-Mode.ps1','Eco' if eco else 'Manual','-Directory',str(ext)],check=True)
  if eco:instrument_eco(ext,js)
  else:js.write_text(js.read_text(encoding='utf8').replace("catch{await badge('!')}","catch(e){window.failure=String(e);await badge('!')}").replace('void closeSignal();','window.finished=!failed;window.release=closeSignal;'),encoding='utf8')
  if not eco:wake.write_text(wake.read_text().replace('41000','60000'))
 host=root/'host.json'
 host.write_text(json.dumps(dict(name=name,description='temporary fixture',type='stdio',path=str(bridge),allowed_origins=[f'chrome-extension://{extid}/'])))
 keys=[]
 try:
  for vendor in vendors.values():
   key=chr(92).join(['Software',*vendor.split('/'),'NativeMessagingHosts',name])
   with winreg.CreateKey(winreg.HKEY_CURRENT_USER,key) as k:winreg.SetValueEx(k,'',0,winreg.REG_SZ,str(host))
   keys.append(key)
  with sync_playwright() as pw:run(pw)
 finally:
  ui.shutdown();ui.close_windows()
  for key in keys:winreg.DeleteKey(winreg.HKEY_CURRENT_USER,key)
  for label,exe in browsers.items():
   data=dirs[label]
   for p in processes():
    try:p.terminate()
    except psutil.Error:pass
  time.sleep(1)

