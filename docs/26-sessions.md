# Tự lưu và khôi phục phiên · 0.18.1

Cài mới từ ZIP có thể chọn trực tiếp thư mục `dist/Aether Sessions Eco` khi nạp tiện ích đã giải nén, bỏ qua lệnh Session-Mode.ps1. Chỉ nạp một bản tiện ích trong mỗi profile vì chúng có cùng ID. Thư mục tương ứng trong cây phát triển là `dist/0.18.1/Aether Sessions Eco`.

Với profile đã liên kết, giữ nguyên thư mục tiện ích từng dùng cho mỗi profile. Khi cập nhật, chép các tệp mới của tools/aether-tabs vào đó, chạy lệnh chuyển chế độ với đường dẫn tới thư mục này rồi tải lại Aether Sessions trong từng profile. Tránh gỡ tiện ích vì có thể mất dữ liệu phiên đã lưu. Phiên bản nguồn mặc định là Auto.

~~~powershell
# Trong thư mục Aether Smoke sau giải nén
pwsh -NoProfile -File tools/Register-Browser.ps1
pwsh -NoProfile -File tools/Session-Mode.ps1 Eco -Directory tools/aether-tabs
~~~

Trong cây phát triển, dùng `-ReleaseDir dist/0.18.1` cho Register-Browser.ps1 khi chuyển sang bản mới. Nếu đã liên kết bàn, mở Ctrl+K, tìm `ws: 1` và Enter để khôi phục và kích hoạt theo dõi. F8 lưu ngay trên bàn đã chọn. Đợi báo lưu xong trước khi tắt trình duyệt. [Liên kết ban đầu](16-bar-10.md) · [Cơ chế và giới hạn Eco](21-eco.md).

## Thay đổi

- Bar cho phép 16 giây để nhận lệnh. Khi Bridge lấy lệnh, Bar chờ riêng tối đa 25 giây, tiện ích dành tối đa 22 giây cho kết nối và xử lý. Edge được thử lại một lần nếu lệnh còn nguyên và chưa nhận. Khi lưu, thử lại chỉ diễn ra nếu profile còn hoạt động.
- Nếu lệnh lỗi, Bar tiếp tục theo dõi profile đã bật Eco và còn liên kết để nhận thay đổi tiếp theo. Thao tác lỗi chưa được bảo đảm đã lưu. Không tự phát lại thao tác đã nhận.
- Khôi phục thông thường chỉ lấy bản hiện tại. Bản trước chỉ được tải khi yêu cầu quay lại. Tự lưu so sánh trực tiếp từng thuộc tính thay cho tạo hai chuỗi JSON lớn. Tra nhóm theo ID. Các thay đổi này giảm cấp phát tạm trong JavaScript, không loại bỏ renderer.
- Mỗi lần gọi vẫn qua trang tiện ích ngắn hạn trong profile tương ứng. Lệnh gửi cho cả bàn được xử lý lần lượt. Eco có thể bỏ lỡ thay đổi khi đóng trình duyệt sớm hoặc khi trình duyệt chưa ghi tệp phiên. Chỉ lưu tab HTTP(S) đủ điều kiện và trạng thái được hỗ trợ. Không khôi phục nội dung biểu mẫu, lịch sử trong tab, cookie hoặc cửa sổ riêng tư.

## Bằng chứng

[Edge tải cao](../results/sessions181/edge/run.txt) chạy trên desktop Windows riêng với Chrome và Edge cài trên máy, hai profile tạm mỗi trình duyệt. Từng profile có hai cửa sổ, bốn tab, một tab ghim, hai URL trùng, một tab tắt tiếng, một nhóm có tên, màu và trạng thái thu gọn. Bài thử tạo hai Web Worker tải CPU trong 3,5 giây, chờ 9,2 giây trước bước ổn định và thêm 10,5 giây khi đã nhận lệnh ở Edge Profile 2. Edge Profile 3 đóng trang thử trước lần nhận đầu. Kết quả đủ cả 16 tab trên 8 cửa sổ sau 55,96 giây. Đây là thời gian có gây lỗi chủ động.

[Auto](../results/sessions181/auto.txt) · [Manual](../results/sessions181/manual.txt) · [Eco](../results/sessions181/eco.txt) chạy Chromium headless với dữ liệu tạm. Eco còn có lần giữ lệnh đã nhận 16,5 giây. [Bộ so sánh](../results/sessions181/equality.txt) kiểm tra 20 thuộc tính và thay đổi ở cuối danh sách 10.000 tab giả lập. [Kiểm thử Rust](../results/sessions181/rust.txt) đạt 66, bỏ qua 11.

## RAM của bốn profile

[Nhật ký](../results/sessions181/eco/run.txt) · [Tổng hợp](../results/sessions181/eco/summary.txt) · Chrome 159.0.8154.113 và Edge 159.0.4402.78. Đủ 20 phản hồi qua năm đợt, kiểm tra cả URL từng profile và thuộc tính nhóm trong trạng thái mở và bản lưu. Mỗi đợt xử lý lần lượt bốn profile.

| Tình huống | Working set cao nhất quan sát (MiB) |
|---|---:|
| [Thao tác thông thường](../results/sessions181/eco/active.csv) | 46,15 |
| [Mở nguội](../results/sessions181/eco/cold.csv) | 106,64 |
| [Tự lưu](../results/sessions181/eco/auto.csv) | 116,51 |
| [Lưu bằng F8](../results/sessions181/eco/save.csv) | 113,33 |
| Khởi động lại từ bản tự lưu và mở bù | Không đủ dữ liệu nhận diện renderer |

Trung vị 12 mẫu thao tác là 45,89 MiB WS và 15,30 MiB bộ nhớ riêng thường trú (USS). Các đỉnh tính Bar + Bridge thử nghiệm + renderer tiện ích được nhận diện ở cùng mẫu. Không tính trình giám sát Shell riêng, các tab web, lõi trình duyệt, GPU hoặc công cụ đo. Tổng WS có thể đếm lặp trang chia sẻ và lấy mẫu có thể bỏ sót đỉnh ngắn. Riêng tại đỉnh F8, Bar 46,19 MiB, Bridge 5,08 MiB và một renderer 62,06 MiB. Chưa đạt 30–50 MB trong lúc xử lý phiên và chưa chứng minh được giảm đỉnh so với bản cũ.

Bộ đo chạy trên desktop Windows không nhận nhập liệu. Chỉ bản thử nghiệm tạo xung CPU 240 ms, thêm khoảng chờ 420 ms khi khôi phục và báo kết quả qua máy cục bộ. Đối chiếu xung với tiến trình có cờ --extension-process. Bỏ kết quả bộ nhớ của cả đợt khi thiếu PID tin cậy. Phương pháp và desktop khác bài 0.14. Không so trực tiếp chênh lệch như kết quả A/B. Không ép giới hạn working set.

## Chạy lại

Chuẩn bị bản cold-fixture như [0.14](21-eco.md), chép hai EXE thử vào out/cold, rồi biên dịch lại bản chuẩn. Dùng Python có Playwright, psutil và Chromium thử nghiệm. Thay hai đường dẫn trình duyệt theo máy. Chạy lần lượt, chờ từng lệnh hoàn tất.

~~~powershell
python -X utf8 tools/test-sessions.py --eco --slow-claim
node tools/test-eco.cjs
python -X utf8 tools/isolated-multi.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe" --eco
python -X utf8 tools/isolated-multi.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe" --edge-load
$env:AETHER_RESULTS='results/sessions181/eco'
python tools/multi-report.py --eco
~~~
