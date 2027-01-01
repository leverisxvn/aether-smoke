const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const code=fs.readFileSync(__dirname+'/aether-tabs/sessions.js','utf8');
const ctx={chrome:{storage:{},runtime:{getManifest:()=>({version_name:'0.18.1 Eco'})}},window:{}};
vm.runInNewContext(code.replace('function samePages','globalThis.equal=function samePages'),ctx);
const page={id:4,focused:true,state:'normal',box:{top:1,left:2,width:640,height:480},
 labels:[{title:'Lab',color:'blue',collapsed:false}],
 tabs:[{url:'https://fixture.test/1',active:true,pinned:true,muted:false,group:-1},
       {url:'https://fixture.test/2',active:false,pinned:false,muted:false,group:0}]};
const before=[page];
const reversed=o=>Array.isArray(o)?o.map(reversed):o!==null&&typeof o==='object'?
 Object.fromEntries(Object.entries(o).reverse().map(([k,v])=>[k,reversed(v)])):o;
assert(ctx.equal(before,reversed(before)));
assert(!ctx.equal(before,[]));
let tests=0;
function changes(path,o){
 for(const [key,v] of Object.entries(o)){
  if(typeof v==='object'){changes([...path,key],v);continue}
  const after=structuredClone(before);
  const target=path.reduce((a,k)=>a[k],after);
  target[key]=typeof v==='boolean'?!v:typeof v==='string'?v+'X':v+1;
  assert(!ctx.equal(before,after),[...path,key].join('.'));
  tests++;
 }
}
changes([],before);
const large=[{...page,tabs:Array.from({length:10000},(_,i)=>({...page.tabs[1],url:'https://fixture.test/'+i}))}];
const copy=structuredClone(large);
assert(ctx.equal(large,copy));
copy[0].tabs.at(-1).muted=true;
assert(!ctx.equal(large,copy));
console.log('PASS key order, window removal, '+tests+' property changes, last tab in 10000');
