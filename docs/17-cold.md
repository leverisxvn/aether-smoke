# Khởi động nguội và RAM của Aether Bar

Chrome 159.0.8154.113 và Microsoft Edge 159.0.4402.78 được chạy riêng, mỗi lần một profile thử có tiện ích và một cầu nối. Trước khi gửi Enter vào kết quả bàn 1 trong Bar, bài thử đợi cả 12 tiến trình đã ghi nhận của phiên thử thoát và kiểm tra không còn trình duyệt mang đường dẫn dữ liệu tạm. Chrome cá nhân vẫn hoạt động tách biệt. Bài thử dùng bản Bar release có tính năng cold-fixture, chỉ định EXE, thư mục dữ liệu tạm và cổng đo cục bộ. Đường tìm EXE tự động của bản phát hành chưa được kiểm tra đầu cuối.

Bài thử xác nhận profile Profile 2, hai cửa sổ có nội dung web, bốn tab theo đúng thứ tự trong từng cửa sổ, hai URL trùng có chủ đích, ghim và chọn tab, tắt tiếng một bản trùng, nhóm Aether test màu xanh thu gọn. Không tính trang hệ thống vào số tab web. Edge đã tự khôi phục nhóm cùng một trang MSN dành cho tab mới. Bar bỏ qua trang đó khi nhận diện nhóm và bổ sung tab ghim thiếu.

## RAM sau khôi phục

Mỗi dòng có 24 mẫu. Đơn vị MiB, các số là trung vị trừ hai cột cao nhất. Tổng tính từ các tiến trình trong cùng lượt lấy mẫu. WS là bộ nhớ thường trú gồm cả trang dùng chung. USS là phần thường trú riêng từng tiến trình. Hai chỉ số này không đo chính xác số byte tăng thêm do mã tiện ích. Bài thử đo toàn renderer chứa worker, không cộng các renderer trang web, tiến trình chính hay GPU của trình duyệt. Mức cao nhất trong bảng chỉ áp dụng sau khôi phục, không đo đỉnh lúc khởi động.


|Trình duyệt|Giai đoạn|Bar WS|Bridge WS|Renderer WS|Tổng WS|WS cao nhất|Tổng USS|USS cao nhất|
|---|---|---:|---:|---:|---:|---:|---:|---:|
|Chrome|Nghỉ|37,20|5,18|47,16|89,54|90,10|25,50|26,15|
|Chrome|Thao tác|40,94|5,18|47,26|93,38|93,91|26,88|27,45|
|Chrome|Sau thao tác|41,46|5,14|47,28|93,88|93,92|27,40|27,45|
|Edge|Nghỉ|38,03|5,18|50,00|93,21|94,25|27,23|28,30|
|Edge|Thao tác|41,31|5,18|50,08|96,57|97,00|28,17|28,59|
|Edge|Sau thao tác|41,84|5,14|50,12|97,10|97,14|28,66|28,71|

Trong mỗi lần đo, tạo tải ngắn trên worker hai lần và đối chiếu thời gian CPU để xác định PID. Chỉ bắt đầu lấy mẫu sau bước nhận diện. Các pha gồm để yên, tương tác tìm bàn và đổi màu nhóm tab, sau đó để yên lại. Máy đo có kết nối công cụ kiểm thử, có thể ảnh hưởng RAM renderer. Không ép Windows cắt working set.

Dữ liệu [Chrome](../results/cold/chrome.csv) và [Edge](../results/cold/edge.csv). Nhật ký [Chrome](../results/cold/chrome.txt) và [Edge](../results/cold/edge.txt).

## Tái lập

Cần Windows x64, Python với Playwright và psutil, PowerShell 7, Rust MSVC. Dùng file EXE trình duyệt có thật. Tạo bản kiểm thử riêng, giữ nguyên bản phân phối trong dist. Chạy từng trình duyệt riêng.

~~~powershell
New-Item -ItemType Directory -Force out/cold
cargo build --release --locked --bin aether-lab --features cold-fixture
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
python tools/cold-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/cold-browser.py "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe"
python -X utf8 tools/cold-report.py
cargo build --release --locked
~~~

Bài thử dùng profile tạm và máy chủ HTTP cục bộ. Bản đo dựa trên 0.10 với bản sửa nhóm Edge. Bản 0.10.1 bổ sung tìm EdgeCore và truyền tường minh thư mục dữ liệu khi chạy bản phân phối. Không có cổng gỡ lỗi trong bản phát hành.

