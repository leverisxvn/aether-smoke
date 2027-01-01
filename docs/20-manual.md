# Aether Bar 0.13 · Phiên web theo yêu cầu

## Chọn cách lưu

Bản phát hành giữ **Auto** mặc định để bảo toàn hành vi tự lưu của 0.12. **Manual** dùng trang tiện ích ngắn hạn thay cho service worker. Thay đổi tab sau lần lưu cuối sẽ không được ghi tự động trong chế độ này.

1. Cập nhật Bar, Bridge và tiện ích cùng phiên bản. Nếu cài mới, [liên kết các profile vào cùng một bàn](16-bar-10.md). Nếu đổi đường dẫn, đăng ký lại Bridge.
2. Trong thư mục dự án chạy `pwsh -NoProfile -File tools/Session-Mode.ps1 Manual`. Lệnh thay mục background trong manifest dùng chung của tiện ích. Để chuyển về tự lưu, thay Manual bằng Auto.
3. Tải lại Aether Sessions trong từng profile trên chrome://extensions hoặc edge://extensions. Giữ nguyên thư mục tiện ích và dữ liệu liên kết. Sau khi tải lại, chọn **Mở lại phiên** từ Bar để dùng bản lưu cũ, hoặc **Lưu hiện tại** trong tiện ích nếu muốn dùng nội dung đang mở.
4. Nhấn Ctrl+K, tìm `ws: 1` rồi chọn bàn. **Enter** khôi phục, **F8** lưu các phiên web liên kết vào bàn, **Shift+Enter** chỉ xếp cửa sổ. F8 giữ nguyên bố cục ứng dụng đã lưu. Lưu trước khi đóng trình duyệt. Khi chỉ cần cập nhật một profile, chọn **Lưu hiện tại** ở tiện ích của profile đó.

## Giới hạn

- F8 gửi yêu cầu tới tất cả profile liên kết, có thể khởi chạy trình duyệt đang đóng. Profile chưa mở lại hoặc chưa lưu trong lần chạy này sẽ từ chối F8 để tránh thay bản lưu bằng vài tab ghim. Profile khác vẫn có thể lưu thành công. Nếu bị báo lỗi, kiểm tra giờ lưu trên từng profile. Bản trước giữ được một mốc dự phòng sau lần lưu chủ động.
- Mỗi cửa sổ nội bộ chỉ chạy trong lúc thao tác. Chromium có thể hiện cửa sổ thoáng qua trước khi lệnh thu nhỏ có hiệu lực. Khi mở popup tiện ích, Chromium cũng cần renderer.
- Phạm vi khôi phục là các cửa sổ thường và tab web HTTP(S) đủ điều kiện. Giới hạn về cookie, biểu mẫu, tiến trình đăng nhập và dữ liệu chưa lưu giống [bản 0.12](19-multi.md).
## Kiểm thử

Trên Windows với Rust MSVC, PowerShell 7 và Python có Playwright cùng psutil, thay đường dẫn EXE theo máy. Bản cold-fixture chỉ dùng cho thư mục thử tạm. Xây dựng lại bản release mặc định trước khi đóng gói.

~~~powershell
New-Item -ItemType Directory -Force out/cold
cargo build --release --locked --features cold-fixture
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
Copy-Item target/release/aether-bridge.exe out/cold/aether-bridge.exe
python -X utf8 tools/multi-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe" --manual
cargo build --release --locked
python -X utf8 tools/test-sessions.py
python -X utf8 tools/test-sessions.py --manual
~~~

Bài thử dùng Profile 2 và Profile 3 tạm của mỗi trình duyệt, với tiền tố URL riêng. Không dùng dữ liệu duyệt web của người dùng. Bài đo giữ các trang nội bộ sau phản hồi để nhận diện bốn PID qua hai xung CPU mỗi PID. Sau đó cho chạy hàm đóng trang và đợi PID thoát. Bài Chromium riêng kiểm tra cơ chế tự đóng với thời gian mặc định.

WS là working set của Bar, Bridge và renderer dành cho tiện ích, gồm cả các trang bộ nhớ chia sẻ có thể tính lặp. Không cộng phần lõi trình duyệt, GPU, các trang web và công cụ đo. Đỉnh theo mẫu có thể bỏ sót tiến trình ngắn. Số đo 4 giây đầu có thể cao hơn khi dùng thật vì bộ thử giữ trang để nhận diện PID. Không ép Windows giới hạn RAM.

## Kết quả trên Chrome 159.0.8154.113 và Edge 159.0.4402.78

Cả bốn profile khôi phục đủ 8 cửa sổ và 16 tab, đúng URL theo profile, thứ tự, URL lặp, tab ghim, tab đang chọn, tắt tiếng, tên nhóm, màu và trạng thái thu gọn. Sau lần mở đầu, đổi nhóm từ xanh sang đỏ, lưu bằng F8 rồi đóng cả hai trình duyệt thử. Sau lần khởi động lại, nhóm vẫn đỏ. Cuối cùng đóng một cửa sổ trong mỗi profile và gọi lại bàn khi hai trình duyệt còn mở. Cả bốn cửa sổ thiếu đều trở lại.

| Tình huống Manual | WS trung vị (MiB) | WS cao nhất quan sát (MiB) |
|---|---:|---:|
| Mở lần đầu | — | 251,84 |
| Thao tác sau khi mở | 39,76 | 40,18 |
| Lưu bốn profile bằng F8 | — | 260,40 |
| Khởi động lại từ bản vừa lưu | — | 253,33 |
| Mở lại cửa sổ thiếu | — | 268,92 |
| Thao tác sau khi mở lại | 40,02 | 40,38 |

Hai lượt thao tác có 12 mẫu mỗi lượt. Bài thử tìm kiếm, chuyển bảng trong Bar, đưa cửa sổ trình duyệt lên trước và điều hướng trang thử rồi quay về. Bốn renderer tiện ích thoát sau 0,100–0,104 giây từ lúc bộ thử cho phép đóng trang. Đây không phải thời gian khôi phục. Không tìm thấy target của tiện ích hay Bridge hoạt động trong hai lượt thao tác. Không dùng số đo đó để kết luận về lúc đang lưu, mở popup hay tự lưu nhóm liên tục ở chế độ Auto.

Khi lưu bằng F8, bộ lấy mẫu chỉ bắt được 2 PID Bridge trong 4 phản hồi thành công. Đỉnh lúc lưu có thể bị đánh giá thấp. Một lần mở nguội chạy đồng thời với bài thử Chromium khác đã không thấy tab khôi phục trên Edge trong thời gian kiểm tra. Chưa xác định nguyên nhân. Bài chạy riêng hoàn chỉnh phía trên xác nhận chức năng, chưa chứng minh độ ổn định khi máy chịu tải cao.

Chạy `python tools/multi-report.py --manual` để tổng hợp [mở lần đầu](../results/manual/cold.csv), [F8](../results/manual/save.csv), [khởi động lại](../results/manual/restart.csv), [mở lại](../results/manual/warm.csv) và [thao tác](../results/manual/active.csv).

[Nhật ký bốn profile](../results/manual/run.txt) · [Thử Manual](../results/manual/manual.txt) · [Thử Auto](../results/manual/auto.txt) · [Kiểm thử Rust](../results/manual/rust.txt)
