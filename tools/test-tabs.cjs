const vm = require('node:vm'), assert=require('node:assert/strict'), fs=require('node:fs');
const element=()=>({children:[],append(...nodes){this.children.push(...nodes)}});
const buttons={'#copy':element(),'#all':element(),main:element()};
const tabs=['https://one.test/','file:///notes','https://two.test/','https://private.test/','https://one.test/','https://user:demo@three.test/','chrome://settings'].map((url,index)=>({index,url,incognito:index===3,active:index===2})).reverse();
let result;
const context={URL,document:{createElement:element,querySelector:id=>buttons[id]},navigator:{clipboard:{writeText:t=>result=t}},chrome:{tabs:{query:async opts=>{assert.equal(opts.currentWindow,true);return tabs}}}};
(async()=>{
 await vm.runInNewContext(fs.readFileSync(__dirname+'/aether-tabs/tabs.js','utf8'),context);
 assert.equal(buttons.main.children.length,3);
 await buttons['#copy'].onclick();
 assert.equal(result,'https://two.test/');
 buttons['#all'].onclick();
 await buttons['#copy'].onclick();
 assert.equal(result,'https://one.test/\nhttps://two.test/');
 buttons['#all'].onclick();
 assert.equal(buttons['#copy'].disabled,true);
 console.log('PASS mocked browser · active selection, order, deduplication, private and restricted pages');
})().catch(e=>{console.error(e);process.exitCode=1});