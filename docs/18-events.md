# Aether Bar 0.11 · Phiên trình duyệt theo sự kiện

## Cập nhật

Cập nhật cả Bar, aether-bridge.exe và [tiện ích](../tools/aether-tabs/). Tải lại tiện ích trên trang quản lý của từng profile. Nếu chương trình còn chạy bản cũ, ngắt kết nối bằng cách tải lại tiện ích trước khi thay file EXE. Khi chuyển thư mục, đăng ký lại bằng `pwsh -NoProfile -File tools/Register-Browser.ps1`. Giữ nguyên dữ liệu profile. Các bước liên kết lần đầu trong [hướng dẫn 0.10](16-bar-10.md) vẫn áp dụng.

## Kết quả

Mục tiêu 30–50 MB đạt khi nghỉ sau khi worker ngừng chạy. Trong lúc khôi phục hoặc chỉnh nhóm, tổng working set vượt 50 MB.

Đơn vị MiB. Các cột là trung vị trừ hai cột cao nhất. WS gồm bộ nhớ dùng chung. USS chỉ tính trang riêng. Cột khôi phục là giá trị lớn nhất quan sát được trong các mẫu đồng thời, có thể bỏ sót đỉnh ngắn.

| Trình duyệt | Khôi phục cao nhất | Thao tác | Nghỉ | Nghỉ cao nhất | USS khi nghỉ |
|---|---:|---:|---:|---:|---:|
| Chrome | 86,09 | 86,39 | 38,09 | 38,09 | 14,38 |
| Edge | 88,06 | 88,05 | 37,58 | 37,64 | 13,87 |

## Cơ chế

- Khi chọn bàn, Bar tạo yêu cầu có thời hạn cho từng profile và mở trang tạm tại 127.0.0.1 trên cổng ngẫu nhiên. Thẻ tạm có thể hiện thoáng qua và địa chỉ cục bộ có thể xuất hiện trong lịch sử. Trang không chứa URL của phiên. Bar chỉ lắng nghe trong lúc chờ phản hồi, tối đa khoảng 9 giây.
- Sự kiện mở tab đánh thức tiện ích. Bridge kiểm tra profile, bàn và yêu cầu dùng một lần, chuyển xác nhận, sau đó thoát. Khi mở lại từ trạng thái nghỉ, đóng tab tạm trước khi áp dụng trạng thái để tránh đổi tab đang chọn. Bỏ vòng kiểm tra 400 ms của Bridge. Khi đang khôi phục, Bar còn kiểm tra phản hồi mỗi 65 ms tới khi nhận kết quả hoặc hết hạn.
- Khi có thay đổi tab, tiện ích tự lưu cục bộ sau 1,15 giây yên lặng. Trình duyệt quyết định khi nào giải phóng worker. Thao tác liên tục, công cụ gỡ lỗi hoặc tiện ích khác có thể khiến RAM thực tế khác phép thử. Lưu phiên web không bao gồm dữ liệu biểu mẫu, nội dung chưa lưu, cookie hay lịch sử điều hướng.

## Phương pháp đo

Mỗi lần chạy một trình duyệt với hai profile tạm, chỉ Profile 2 liên kết. Xác nhận các tiến trình thử đã thoát trước khi khởi động nguội. Kiểm tra hai cửa sổ, bốn tab, hai URL trùng có chủ đích, thứ tự, tab ghim và đang chọn, tab tắt tiếng cùng tên, màu và trạng thái thu gọn của nhóm. Đổi nhóm từ xanh sang đỏ, ngắt công cụ đo trình duyệt, đợi PID renderer của worker thoát. Sau đó đo 16 lần khi trình duyệt vẫn mở và gọi lại bàn để kiểm tra bản lưu mới.

Đo tổng WS của Bar, Bridge và toàn bộ renderer chứa worker. Nhận diện renderer bằng hai đợt tải CPU ngắn trước bài đo hoạt động. Không tính các tiến trình khác của Chrome hoặc Edge. Không ép giới hạn, không cắt working set. Thử riêng từng trình duyệt, chưa đo hai profile hoạt động đồng thời. Bản thử release dùng cold-fixture để chỉ định EXE, thư mục dữ liệu tạm và cổng đo. Bản phân phối không bật cổng đo.

- Chrome [nhật ký](../results/events/chrome.txt), [khôi phục](../results/events/chrome-restore.csv), [hoạt động và nghỉ](../results/events/chrome.csv).
- Edge [nhật ký](../results/events/edge.txt), [khôi phục](../results/events/edge-restore.csv), [hoạt động và nghỉ](../results/events/edge.csv).
- [Thử bổ sung Chromium](../results/events/chromium.txt) và [kết quả Rust](../results/events/rust.txt).

Để tái lập với PowerShell 7, Python có Playwright, psutil và Rust MSVC, thay đường dẫn EXE theo máy.

~~~powershell
New-Item -ItemType Directory -Force out/cold
cargo build --release --locked --features cold-fixture
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
Copy-Item target/release/aether-bridge.exe out/cold/aether-bridge.exe
python tools/cold-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe"
python tools/cold-browser.py "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe"
python -X utf8 tools/event-report.py
cargo build --release --locked
~~~

