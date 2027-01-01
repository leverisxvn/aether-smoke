const list=document.querySelector('main'),copy=document.querySelector('#copy'),all=document.querySelector('#all');
const rows=[];
function selected(){return [...new Set(rows.filter(r=>r.checked).map(r=>r.value))]}
function refresh(){
 const set=selected();
 copy.disabled=!set.length || set.length>32 || set.join('\n').length>4096;
 copy.textContent=set.length&&copy.disabled?'Chọn tối đa 32 URL và 4.096 ký tự':'Sao chép · '+set.length+' trang';
 all.textContent=rows.every(r=>r.checked)?'Bỏ chọn':'Chọn tất cả';
}
all.onclick=()=>{const on=rows.some(r=>!r.checked);rows.forEach(r=>r.checked=on);refresh()};
copy.onclick=async()=>{
 try{await navigator.clipboard.writeText(selected().join('\n'));copy.textContent='Đã sao chép · Mở Aether Bar'}
 catch{copy.textContent='Chưa ghi được clipboard'}
};
chrome.tabs.query({currentWindow:true}).then(tabs=>{
 for(const t of tabs.sort((a,b)=>a.index-b.index)){
  if(t.incognito || !/^https?:\/\//.test(t.url))continue;
  const url=new URL(t.url);
  if(url.username||url.password||url.hostname.includes(':'))continue;
  const label=document.createElement('label'),check=document.createElement('input'),name=document.createElement('span'),host=document.createElement('small');
  check.type='checkbox';check.checked=t.active;check.value=t.url;check.onchange=refresh;
  name.textContent=t.title||url.hostname;host.textContent=url.hostname;label.title=t.url;
  name.append(host);label.append(check,name);list.append(label);rows.push(check);
 }
 if(!rows.length)list.textContent='Cửa sổ này chưa có trang web phù hợp.';
 refresh();
});