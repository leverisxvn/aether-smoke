// This document is opened only in a dedicated Chromium app window.
(async()=>{
 const nonce=location.hash.slice(1);
 if(!/^\d{1,16}$/.test(nonce))return;
 const win=await chrome.windows.getCurrent();
 if(['app','popup'].includes(win.type)&&win.state!=='minimized'){
  await chrome.windows.update(win.id,{state:'minimized'}).catch(()=>{});
 }
 if(window.signalSession)return window.signalSession(nonce);
 await chrome.runtime.sendMessage({op:'wake',nonce});
})().catch(()=>{});
// Startup (16 s) and claimed work (22 s) have separate budgets.
setTimeout(()=>window.close(),41000);
