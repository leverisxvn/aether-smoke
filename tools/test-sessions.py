"""Temporary profiles, local fixture pages and unique temporary Native Messaging keys."""

import tempfile,os,winreg,json,uuid,shutil,time,sys,subprocess
eco='--eco' in sys.argv
manual='--manual' in sys.argv or eco
mode='Eco' if eco else 'Manual' if manual else 'Auto'
slow='--slow-claim' in sys.argv
from pathlib import Path
from playwright.sync_api import sync_playwright
EXT='pbfnfeoencmodlmlmddolegmgaidmdjp'
run=uuid.uuid4().hex
name='app.aether.fixture_'+run
keys=[]
def install(root):
    manifest=root/'host.json'
    manifest.write_text(json.dumps(dict(name=name,description='fixture',type='stdio',path=str(Path('target/release/aether-bridge.exe').resolve()),allowed_origins=[f'chrome-extension://{EXT}/'])))
    for browser in (r'Google\Chrome','Chromium','Google\\Chrome for Testing'):
        key='Software\\'+browser+'\\NativeMessagingHosts\\'+name
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER,key) as k:
            keys.append(key)
            winreg.SetValueEx(k,'',0,winreg.REG_SZ,str(manifest))
def launch(p,root,ext,user):
    ctx=p.chromium.launch_persistent_context(str(root/'userdata'),channel="chromium",headless=True,
        args=['--profile-directory='+('Profile 2' if user=='alpha' else 'Default'),f'--disable-extensions-except={ext}',f'--load-extension={ext}','--disable-background-networking'],
        env={**os.environ,'LOCALAPPDATA':str(root)})
    ctx.route('http://aether.test/**',lambda route:route.fulfill(body='<title>fixture</title>'))
    view=ctx.new_page()
    view.goto(f'chrome-extension://{EXT}/tabs.html')
    view.wait_for_timeout(350)
    return ctx,view
def call(page,op):
    ans=page.evaluate("op=>(window.sessionAction||((msg)=>chrome.runtime.sendMessage(msg)))({op,profile:'Profile 2',desk:1})",op)
    assert not ans.get('error'),ans
    return ans
def check(page):
    data=page.evaluate("""async()=>{
    const wins=await chrome.windows.getAll({populate:true});
    return {tabs:wins.map(w=>w.tabs.filter(t=>t.url.startsWith('http://aether.test')).map(t=>[t.url.split('/').pop(),t.pinned,t.active,t.mutedInfo.muted,t.groupId>=0])).filter(x=>x.length),groups:(await chrome.tabGroups.query({})).map(g=>[g.title,g.color,g.collapsed])}
    }""")
    assert sorted(data['tabs'],key=len)==[[['c',False,True,False,False]],[['a',True,True,False,False],['b',False,False,False,True],['b',False,False,True,True]]],data
    assert data['groups']==[['Bản thảo','blue',True]],data
with tempfile.TemporaryDirectory(prefix='AetherSessions-') as folder:
    root=Path(folder)
    desk=root/'AetherSmoke/workspaces'
    desk.mkdir(parents=True)
    (desk/'desk-1-v1.json').write_text('[]')
    ext=root/'extension'
    shutil.copytree('tools/aether-tabs',ext)
    subprocess.run(['pwsh','-NoProfile','-File','tools/Session-Mode.ps1',mode,'-Directory',str(ext)],check=True)
    js=ext/'sessions.js'
    code=js.read_text(encoding='utf8').replace('app.aether.sessions',name)
    if slow:
        code=code.replace('let ok=false;', 'let ok=false; if(id===1001)await new Promise(r=>setTimeout(r,16500));')
        assert '16500' in code
    js.write_text(code,encoding='utf8')
    try:
        install(root)
        with sync_playwright() as p:
            ctx,page=launch(p,root,ext,'alpha')
            print('Browser',page.evaluate('navigator.userAgent'),flush=True)
            page.evaluate("""async()=>{
              const create=url=>chrome.tabs.create({url:'http://aether.test/'+url,active:false});
              const a=await create('a'), b=await create('b'), c=await create('b');
              await chrome.tabs.update(a.id,{pinned:true,active:true});
              await chrome.tabs.update(c.id,{muted:true});
              const gid=await chrome.tabs.group({tabIds:[b.id,c.id]});
              await chrome.tabGroups.update(gid,{title:'Bản thảo',color:'red',collapsed:true});
              await chrome.windows.create({url:'http://aether.test/c',focused:false});
            }""")
            page.wait_for_timeout(800)
            state=call(page,'bind')
            assert state['count']==4 and state['windows']==2,state
            page.evaluate("async()=>chrome.tabGroups.update((await chrome.tabGroups.query({}))[0].id,{color:'blue'})")
            page.wait_for_timeout(2200)
            if manual:
                assert not ctx.service_workers
                assert page.evaluate("async()=>(await chrome.storage.local.get('saved')).saved.pages.find(p=>p.labels.length).labels[0].color")=='red'
                call(page,'save')
            state=call(page,'status')
            assert state['live'],state
            page.reload()
            page.wait_for_timeout(450)
            dest=Path(os.environ.get('AETHER_RESULTS','results/manual'))
            dest.mkdir(exist_ok=True,parents=True)
            page.locator('body').screenshot(path=str(dest/f'sessions-{mode.lower()}.png'))
            route=state['route']['id']
            print('PASS bind, multi-window snapshot and', 'manual save' if manual else 'autosave',flush=True)
            ctx.close()
            ctx,page=launch(p,root,ext,'beta')
            assert not call(page,'status').get('route')
            ctx.close()
            assert (root/'userdata/Profile 2/Local Extension Settings'/EXT).is_dir()
            assert json.loads((desk/f'profile-{route}.json').read_text())['profile']=='Profile 2'
            ctx,page=launch(p,root,ext,'alpha')
            assert not call(page,'status')['live']
            for nonce in ([1000,1001,1002,1003] if eco else [1000,1001,1002]):
                req=desk/f'profile-{route}.request'
                reply=desk/f'profile-{route}.reply'
                if nonce==1003:
                    await_change="async()=>chrome.tabGroups.update((await chrome.tabGroups.query({}))[0].id,{color:'green'})"
                    page.evaluate(await_change)
                req.write_text('save 1 1000' if nonce==1000 else 'eco 1 1003' if nonce==1003 else f'1 {nonce}')
                start=time.monotonic()
                page.evaluate("n=>chrome.windows.create({type:'popup',url:chrome.runtime.getURL('wake.html#'+n)})",nonce)
                for _ in range(330 if slow else 100):
                    if reply.exists():break
                    page.wait_for_timeout(80)
                if not reply.exists():
                    print('ticket',req.exists(),[(p.url,p.evaluate("typeof window.signalSession")) for p in ctx.pages],flush=True)
                status='false' if nonce==1000 else 'eco' if eco else 'true'
                assert reply.read_text()==f'{nonce} {status}'
                if slow and nonce==1001:
                    assert time.monotonic()-start>=16.5
                    print('PASS delayed claim, elapsed seconds',round(time.monotonic()-start,2),flush=True)
                reply.unlink()
                page.wait_for_timeout(400)
                assert not any('wake.html' in p.url for p in ctx.pages)
                if nonce==1000:
                    print('PASS cold save refused',flush=True)
                    continue
                if nonce==1003:
                    assert page.evaluate("async()=>(await chrome.storage.local.get('saved')).saved.pages.find(p=>p.labels.length).labels[0].color")=='green'
                    print('PASS Eco automatic checkpoint after group change',flush=True)
                    continue
                check(page)
                print('PASS native restore',nonce,'profile isolation, duplicate URLs, active, muted, pinned, group title, updated color, collapsed state',flush=True)
            call(page,'unbind')
            assert not (desk/f'profile-{route}.json').exists()
            ctx.close()
    finally:
        for key in keys:winreg.DeleteKey(winreg.HKEY_CURRENT_USER,key)

