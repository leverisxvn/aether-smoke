const economical=chrome.runtime.getManifest().version_name?.endsWith(' Eco');
const manual=!!window.sessionAction;
const el=id=>document.getElementById(id);
async function run(op){
 if(op==='unbind'&&!confirm('Gỡ liên kết và xóa bản lưu trong tiện ích?'))return;
 if(op==='bind'&&el('bind').dataset.bound&&!confirm('Dùng phiên hiện tại thay cho bản đã lưu và cập nhật liên kết?'))return;
 try{
 const msg={op,profile:el('profile').value,desk:el('desk').value};
 const s=await (manual?window.sessionAction(msg):chrome.runtime.sendMessage(msg));
 if(s.error)throw Error(s.error);
 if(s.route){
  el('profile').value=s.route.profile;el('desk').value=s.route.desk;
  el('bind').dataset.bound='yes';
 }else delete el('bind').dataset.bound;
 el('summary').textContent=s.route?'Bàn '+s.route.desk+' · '+s.windows+' cửa sổ · '+s.count+' tab · '+new Date(s.time).toLocaleTimeString('vi-VN'):'Chưa liên kết';
 el('status').textContent=s.route?(economical?'Eco · Mở từ Bar để tự lưu · F8 lưu ngay':manual?'Lưu theo yêu cầu · F8 trên bàn đã chọn trong Bar':s.live?'Tự lưu khi có thay đổi':'Bản lưu đang được giữ. Mở lại hoặc lưu phiên mới.'):'Tạo bàn trong Bar trước khi liên kết.';
 for(const key of ['restore','save','unbind'])el(key).disabled=!s.route;
 el('previous').disabled=!s.backup;
 }catch(e){el('status').textContent=e.message+' · Kiểm tra Register-Browser.ps1'}
}
for(const id of ['bind','save','unbind','restore','previous'])el(id).onclick=()=>run(id);
if(economical)el('policy').textContent='Giữ Bar chạy. Nhấn F8 trước khi đóng trình duyệt.';
else if(manual)el('policy').textContent='Chọn Lưu hiện tại trước khi đóng trình duyệt.';
run('status');