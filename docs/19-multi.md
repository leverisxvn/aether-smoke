# Aether Bar 0.12 · Khôi phục nhiều profile

Cập nhật Bar, Bridge và [tiện ích](../tools/aether-tabs/). Tải lại Aether Sessions trong từng profile tại chrome://extensions hoặc edge://extensions. Giữ nguyên dữ liệu tiện ích. Nếu chuyển thư mục, chạy lại `pwsh -NoProfile -File tools/Register-Browser.ps1`. Khi liên kết lần đầu, làm theo [hướng dẫn](16-bar-10.md) và chọn cùng một bàn cho các profile muốn mở chung.

## Cơ chế

- Bỏ máy chủ HTTP, cổng ngẫu nhiên và tab 127.0.0.1. Mỗi profile mở một cửa sổ ứng dụng Chromium dành riêng cho wake.html trong tiện ích. Trang yêu cầu thu nhỏ ngay khi tải, gửi mã của lượt khôi phục cho worker, rồi đóng sau khi đã có cửa sổ thường hoặc khi Bridge trả kết quả. Nếu mất kết nối có bộ hẹn giờ đóng dự phòng. Không xóa lịch sử từ phiên bản trước.
- Worker chỉ nhận lệnh đánh thức từ trang nội bộ đúng mã, Bridge kiểm tra yêu cầu dùng một lần của đúng profile và bàn. Khi mở nguội, đợi trình duyệt dựng lại các tab ghim 1,35 giây trước khi gọi Bridge. Hết thời hạn thì ngắt cổng Native Messaging.
- Chuyển tiêu điểm giữa các cửa sổ không còn tự đánh thức worker. Vì vậy nếu chỉ đổi cửa sổ đang chọn, trạng thái tập trung được lưu ở lần thay đổi tab, nhóm, kích thước hoặc lưu thủ công tiếp theo. Không đảm bảo thứ tự chồng cửa sổ giữa các profile. Dữ liệu phiên giới hạn ở các tab HTTP(S) hợp lệ và thông tin bố cục, không lưu biểu mẫu, cookie hay lịch sử điều hướng.
- Cửa sổ nội bộ có thể xuất hiện trên thanh tác vụ hoặc lóe lên trước khi mã của trang chạy. Phép thử kiểm tra trạng thái cửa sổ sau lệnh thu nhỏ và trước lệnh khôi phục, không quay từng khung hình của desktop.

## Phép thử

Chrome 159.0.8154.113 và Edge 159.0.4402.78 trên Windows. Dùng Profile 2 và Profile 3 riêng cho mỗi trình duyệt, thư mục dữ liệu tạm, khóa Native Messaging thử riêng. Mỗi profile có 2 cửa sổ, 4 tab và nhóm riêng. URL trang thử dùng HTTP cục bộ với đường dẫn riêng cho mỗi profile. Các URL này là dữ liệu bài thử. Chương trình phát hành không mở cổng đo hoặc máy chủ HTTP.

1. Xác nhận các tiến trình thử đã thoát. Gọi một lần `ws: 1` từ Bar. Kiểm tra đúng từng profile, thứ tự, URL lặp, ghim, tab đang chọn, tắt tiếng, tên, màu và trạng thái thu gọn nhóm.
2. Đổi màu nhóm trên cả bốn profile trong khi dùng Bar. Ngắt kết nối công cụ đo trình duyệt, đợi cả bốn PID renderer thoát. Mở tìm kiếm và chuyển bảng trong Bar 12 mẫu nữa. Kiểm tra cả hai trình duyệt vẫn chạy và worker chưa thức lại.
3. Gọi lại bàn, xác nhận màu đỏ đã tự lưu, số lượng tab giữ nguyên, không còn trang đánh thức. Bản thử ghi thêm trạng thái cửa sổ và số phản hồi của Bridge vào bộ nhớ phiên của tiện ích.

## RAM

Cả 4 profile đều trả xác nhận ở cả hai lượt, tổng cộng 8 cửa sổ và 16 tab sau mỗi lượt. Cả 8 lần đo trang nội bộ đều trả về minimized và hidden trước khi gửi lệnh. Các renderer thoát sau 46,79 giây tính từ đầu lượt thử, bao gồm thời gian thao tác.

| Tình huống | WS trung vị (MiB) | WS cao nhất (MiB) | USS trung vị (MiB) |
|---|---:|---:|---:|
| Khôi phục nguội, 7 giây | — | 274,69 | — |
| Khôi phục lại, 5 giây trước khi gắn công cụ đo | — | 275,69 | — |
| Chỉnh nhóm trên cả 4 profile | 281,53 | 282,14 | 74,56 |
| Tìm kiếm và chuyển bảng khi worker đã ngủ | 42,04 | 42,39 | 14,45 |

Trong cả 7 giây mở lại, gồm cả lúc công cụ đo nhận diện PID, WS cao nhất là 281,66 MiB. Riêng Bar dùng 41,58 MiB trung vị khi chỉnh nhóm. Mục tiêu 30–50 MiB đạt khi thao tác riêng trong Bar sau khi worker đã ngủ. Chưa đạt khi các worker đồng thời hoạt động.

Tính tổng working set (WS) của Bar, các Bridge bắt gặp và bốn renderer chứa worker. Các trang dùng chung có thể được tính nhiều lần. USS đo riêng trang riêng của từng tiến trình, không thay cho WS. Loại trừ browser chính, GPU và các renderer trang web khác. Nhận diện PID worker bằng hai đợt tải CPU riêng trước khi đo thao tác. Đỉnh khôi phục là mẫu lớn nhất ghi được, có thể bỏ sót đỉnh ngắn. Không ép working set. Không so trực tiếp với kết quả một profile của 0.11.

[Dữ liệu mở nguội](../results/multi/cold.csv) · [Mở lại](../results/multi/warm.csv) · [Thao tác](../results/multi/active.csv) · [Nhật ký](../results/multi/run.txt) · [Rust](../results/multi/rust.txt) · [Chromium](../results/multi/chromium.txt)

## Tái lập

Cần Python có Playwright và psutil, Rust MSVC cùng desktop Windows đang mở. Điều chỉnh đường dẫn EXE theo máy.

~~~powershell
New-Item -ItemType Directory -Force out/cold
cargo build --release --locked --features cold-fixture
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
Copy-Item target/release/aether-bridge.exe out/cold/aether-bridge.exe
python -X utf8 tools/multi-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe"
python tools/multi-report.py
cargo build --release --locked
~~~
