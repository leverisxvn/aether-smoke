// The same session engine runs either in the automatic worker or in a short-lived page.
if(typeof window==='undefined'||!chrome.runtime.getManifest().background){
const direct=typeof window!=='undefined';
const eco=direct&&chrome.runtime.getManifest().version_name?.endsWith(' Eco')===true;
// Session state stays in this profile. The bridge receives only the route and acknowledgements.
const host='app.aether.sessions';
let debounce, applying=false, revision=0;
const local=chrome.storage.local, memory=chrome.storage.session;
function eligible(s){
 try{
  const u=new URL(s);
  if(u.hostname==='127.0.0.1'&&u.pathname.startsWith('/aether-session/'))return false;
  // Edge exposes its new-tab surface as an HTTPS page on startup.
  if(u.hostname==='ntp.msn.com'&&u.pathname==='/edge/ntp')return false;
  return ['http:','https:'].includes(u.protocol)&&!u.username&&!u.password;
 }
 catch{return false}
}
async function snapshot(){
 const windows=await chrome.windows.getAll({populate:true,windowTypes:['normal']});
 const groups=new Map((await chrome.tabGroups.query({})).map(g=>[g.id,g]));
 const pages=[];
 for(const w of windows){
  if(w.incognito)continue;
  const tabs=[],labels=[];
  const keys=new Map();
  for(const t of w.tabs){
   const url=t.pendingUrl||t.url;
   if(t.incognito||!eligible(url))continue;
   let group=-1;
   if(t.groupId>=0){
    const g=groups.get(t.groupId);
    if(!g)throw Error('Nhóm đang thay đổi');
    if(!keys.has(g.id)){
     keys.set(g.id,labels.length);
     labels.push({title:g.title||'',color:g.color,collapsed:g.collapsed});
    }
    group=keys.get(g.id);
   }
   tabs.push({url,pinned:t.pinned,active:t.active,muted:!!t.mutedInfo?.muted,group});
  }
  if(!tabs.length)continue;
  if(!tabs.some(t=>t.active))tabs[0].active=true;
  pages.push({id:w.id,tabs,labels,state:w.state,focused:w.focused,box:{left:w.left,top:w.top,width:w.width,height:w.height}});
 }
 return pages;
}
async function badge(text){
 await chrome.action.setBadgeText({text});
}
async function save(force=false,automatic=false){
 const check=revision;
 if(applying){if(force)throw Error('Đang mở phiên');return}
 if(!force&&!(await memory.get('live')).live)return;
 const pages=await snapshot();
 if(check!==revision||applying){if(force)throw Error('Phiên đang thay đổi');return}
 if(!pages.length){if(force)throw Error('Chưa có trang HTTP hoặc HTTPS');return}
 const last=(await local.get('saved')).saved;
 if(automatic&&last&&samePages(last.pages,pages))return;
 const patch={saved:{pages,time:Date.now()}};
 if(last&&((force&&!automatic)||last.pages.length>pages.length))patch.previous=last;
 await local.set(patch);
 await badge('');
}
// Compare in place. Storage can return object keys in a different order.
function samePages(a,b){
 return a.length===b.length&&a.every((w,i)=>{
  const v=b[i];
  return w.id===v.id&&w.state===v.state&&w.focused===v.focused&&
   ['left','top','width','height'].every(k=>w.box?.[k]===v.box?.[k])&&
   w.tabs.length===v.tabs.length&&w.tabs.every((t,j)=>{
    const u=v.tabs[j];
    return t.url===u.url&&t.active===u.active&&t.muted===u.muted&&t.pinned===u.pinned&&t.group===u.group;
   })&&w.labels.length===v.labels.length&&w.labels.every((g,j)=>{
    const h=v.labels[j];
    return g.title===h.title&&g.color===h.color&&g.collapsed===h.collapsed;
   });
 });
}
function changed(){
 if(applying||restoring)return;
 revision++;
 clearTimeout(debounce);
 debounce=setTimeout(()=>save().catch(()=>badge('!')),1150);
}
if(!direct){
for(const event of [chrome.tabs.onCreated,chrome.tabs.onRemoved,chrome.tabs.onMoved,chrome.tabs.onAttached,chrome.tabs.onActivated,chrome.windows.onRemoved,chrome.windows.onBoundsChanged,chrome.tabGroups.onUpdated,chrome.tabGroups.onCreated,chrome.tabGroups.onRemoved])event.addListener(changed);
chrome.tabs.onUpdated.addListener((id,change)=>{
 if(['url','pinned','mutedInfo','groupId'].some(k=>k in change))changed();
});
}
function signature(w){
 return JSON.stringify([w.tabs.map(t=>[t.url,t.pinned,t.group]),w.labels.map(g=>[g.title,g.color])]);
}
async function createWindow(w,seed){
 const params={url:w.tabs[0].url,focused:false,type:'normal'};
 if(w.state==='normal')Object.assign(params,w.box);
 let win=seed,ids=[];
 if(seed){
  const tabs=(await chrome.tabs.query({windowId:seed.id,pinned:true}));
  if(tabs.length!==seed.tabs.length||tabs.some((t,i)=>(t.pendingUrl||t.url)!==w.tabs[i].url))throw Error('Tab ghim đang thay đổi');
  ids=tabs.map(t=>t.id);
 }else{
  try{win=await chrome.windows.create(params)}
  catch{win=await chrome.windows.create({url:params.url,focused:false})}
  ids=[win.tabs[0].id];
  if(w.tabs[0].pinned)await chrome.tabs.update(ids[0],{pinned:true});
 }
 for(const t of w.tabs.slice(ids.length)){
  const tab=await chrome.tabs.create({windowId:win.id,url:t.url,index:ids.length,pinned:t.pinned,active:false});
  ids.push(tab.id);
 }
 const groups=[];
 for(let i=0;i<w.labels.length;i++){
  const tabIds=ids.filter((id,j)=>w.tabs[j].group===i);
  groups.push(await chrome.tabs.group({createProperties:{windowId:win.id},tabIds}));
 }
 return {id:win.id,ids,groups};
}
async function settle(){
 // Do not create tabs while Edge is still loading pinned tabs and groups.
 const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 await delay(1350);
 if(!navigator.userAgent.includes('Edg/'))return;
 let last;
 for(let attempt=0;attempt<12;attempt++){
  try{
   const next=JSON.stringify((await snapshot()).map(signature));
   if(next===last)return;
   last=next;
  }catch{last=undefined}
  await delay(300);
 }
 throw Error('Edge đang tải phiên');
}
async function restore(previous=false,settled=false){
 if(applying)throw Error('Đang mở phiên');
 applying=true;revision++;clearTimeout(debounce);
 try{
  const cold=!(await memory.get('live')).live;
  await memory.set({live:false});
  const {saved,previous:backup}=await local.get(previous?['saved','previous']:'saved');
  const target=previous?backup:saved;
  if(!target?.pages?.length)throw Error('Chưa có phiên');
  // Edge can populate its saved groups after the extension starts.
  if(cold&&!settled)await settle();
  const current=await snapshot();
  let focus;
  for(const w of target.pages){
   if(!w.tabs.length||w.tabs.some(t=>!eligible(t.url)))throw Error('URL không phù hợp');
   let match=current.findIndex(v=>signature(v)===signature(w));
   if(cold&&match<0&&w.labels.length){
    const unpinned=w.tabs.filter(t=>!t.pinned);
    const missing=w.tabs.length-unpinned.length;
    const suffix=current.findIndex(v=>signature(v)===signature({...w,tabs:unpinned}));
    if(missing&&suffix>=0){
     const id=current[suffix].id;
     for(const [index,t] of w.tabs.slice(0,missing).entries()){
      await chrome.tabs.create({windowId:id,url:t.url,pinned:true,active:false,index});
     }
     match=suffix;
    }
   }
   let window;
   if(match>=0){
    const [existing]=current.splice(match,1);
    const tabs=(await chrome.tabs.query({windowId:existing.id})).filter(t=>eligible(t.pendingUrl||t.url));
    if(tabs.length!==w.tabs.length||tabs.some((t,i)=>(t.pendingUrl||t.url)!==w.tabs[i].url))throw Error('Cửa sổ đang thay đổi');
    window={id:existing.id,ids:tabs.map(t=>t.id),groups:[...new Set(tabs.map(t=>t.groupId).filter(n=>n>=0))]};
   }else{
    // Chromium may already have recreated just the pinned prefix at startup.
    const seed=current.findIndex(v=>v.tabs.length<w.tabs.length&&v.tabs.every((t,i)=>t.pinned&&w.tabs[i].pinned&&t.url===w.tabs[i].url));
    window=await createWindow(w,seed<0?undefined:current.splice(seed,1)[0]);
   }
   for(let i=0;i<w.tabs.length;i++){
    const t=w.tabs[i];
    await chrome.tabs.update(window.ids[i],{muted:t.muted,...(t.active?{active:true}:{})});
   }
   for(let i=0;i<w.labels.length;i++)await chrome.tabGroups.update(window.groups[i],w.labels[i]);
   if(['maximized','minimized'].includes(w.state))await chrome.windows.update(window.id,{state:w.state});
   if(w.focused&&w.state!=='minimized')focus=window.id;
  }
  if(focus)await chrome.windows.update(focus,{focused:true});
  if(previous)await local.set({saved:backup,previous:saved});
  await memory.set({live:true});await badge('');
 }finally{applying=false}
}
// Only a request issued by the Bar can claim a short-lived ticket.
let restoring=false;
async function wake(tab,nonce){
 const {route}=await local.get('route');
 if(!route||restoring||!/^\d{1,16}$/.test(nonce))return;
 restoring=true;
 revision++;clearTimeout(debounce);
 const closeSignal=async()=>{
  try{
   const current=await chrome.tabs.get(tab.id);
   if(current.url===tab.url)await chrome.tabs.remove(tab.id);
  }catch{}
 };
 // Let Chromium rebuild pinned tabs before starting the short-lived host.
 const cold=!(await memory.get('live')).live;
 if(cold){
  try{await settle()}catch{restoring=false;await closeSignal();await badge('!');return}
 }
 const port=chrome.runtime.connectNative(host);
 let finished=false;
 const timer=setTimeout(()=>{port.disconnect();finish(true)},22000);
 function finish(failed){
  if(finished)return;
  finished=true;
  clearTimeout(timer);
  restoring=false;
  void closeSignal();
  if(failed)void badge('!');
 }
 port.onDisconnect.addListener(()=>{
  void chrome.runtime.lastError;
  finish(true);
 });
 port.onMessage.addListener(async m=>{
  if(m.done||m.error){
   port.disconnect();finish(!m.done);return;
  }
  const id=m.checkpoint??m.restore;
  if(String(id)!==nonce)return;
  let ok=false;
  try{
   if(!direct&&(await chrome.windows.getAll({windowTypes:['normal']})).length)await closeSignal();
   if(m.checkpoint){
    // A cold profile may contain only Chromium's pinned prefix. Never overwrite its snapshot.
    if(cold||m.auto&&!eco)throw Error('Mở lại phiên trước khi lưu');
    await save(true,m.auto);
   }else await restore(false,cold);
   ok=true;
  }catch{await badge('!')}
  try{port.postMessage({id,ok,eco})}catch{}
 });
 port.postMessage({op:'restore',route,nonce});
}
async function handle(msg){
 const {route,saved}=await local.get(msg.op==='status'?['route','saved']:'route');
 if(msg.op==='status')return {route,live:!!(await memory.get('live')).live,time:saved?.time,backup:(await local.getBytesInUse('previous'))>0,count:saved?.pages.reduce((a,b)=>a+b.tabs.length,0),windows:saved?.pages.length};
 if(msg.op==='bind'){
  const profile=msg.profile.trim().split(/[\\/]/).pop();
  if(!/^(Default|Profile \d{1,6})$/.test(profile))throw Error('Dùng Default hoặc Profile 1, Profile 2…');
  const next={id:route?.id||crypto.randomUUID().replaceAll('-',''),desk:Number(msg.desk),browser:navigator.userAgent.includes('Edg/')?'edge':'chrome',profile};
  if(!(await snapshot()).length)throw Error('Mở ít nhất một trang web');
  const result=await chrome.runtime.sendNativeMessage(host,{op:'bind',route:next});
  if(!result.ok)throw Error(result.error==='desk'?'Tạo bàn trong Bar trước':'Kiểm tra profile đã liên kết');
  await local.set({route:next});
  await memory.set({live:true});await save(true);
 }else if(msg.op==='unbind'&&route){
  await chrome.runtime.sendNativeMessage(host,{op:'unbind',route});
  revision++;clearTimeout(debounce);await memory.clear();await local.clear();await badge('');
 }else if(msg.op==='restore'||msg.op==='previous')await restore(msg.op==='previous');
 else if(msg.op==='save'&&route){await save(true);await memory.set({live:true})}
 return handle({op:'status'});
}
if(direct){
 // Serialize operations initiated by popup pages in this profile.
 window.sessionAction=msg=>navigator.locks.request('aether-session',()=>handle(msg));
 window.signalSession=async nonce=>{
  const tab=await chrome.tabs.getCurrent();
  if(!tab||tab.incognito||tab.url!==chrome.runtime.getURL('wake.html#'+nonce))return;
  await wake(tab,nonce);
 };
}else chrome.runtime.onMessage.addListener((msg,sender,respond)=>{
 if(sender.id!==chrome.runtime.id)return;
 if(msg.op==='wake'&&sender.tab&&!sender.tab.incognito&&sender.url===chrome.runtime.getURL('wake.html#'+msg.nonce)){
  wake({id:sender.tab.id,url:sender.url},msg.nonce).catch(()=>badge('!'));return;
 }
 handle(msg).then(respond).catch(e=>respond({error:e.message}));return true;
});

}
