# Trợ năng Windows · 0.20.0

Bar cung cấp cây UI Automation trực tiếp từ cửa sổ Win32. Mở tìm kiếm bằng Ctrl+K, dùng mũi tên lên xuống để chọn, F2 để sửa tên bàn, Enter để mở hoặc xác nhận. Không cần cài dịch vụ riêng. Khi có ứng dụng trợ năng yêu cầu cây, Bar bắt đầu cung cấp các phần tử theo trạng thái giao diện.

## Những phần đã kết nối

| Khu vực | Thao tác |
|---|---|
| Thanh chính | Mở Hôm nay, tìm kiếm, cửa sổ, trợ lý và ứng dụng ghim |
| Tìm kiếm | Đọc hoặc thay truy vấn qua ValuePattern, lấy tên và vị trí của tối đa sáu kết quả trên trang, chuyển tiêu điểm, gọi kết quả bằng InvokePattern |
| Bàn làm việc | Chọn bàn, sửa tên, lưu hoặc hủy |
| Cửa sổ | Chọn, ghim, xếp trái hoặc phải, phóng to, thu nhỏ, xếp lưới và hoàn tác |
| Điều khiển | Mở cài đặt, chụp vùng, thư viện ảnh, đổi trang trộn âm thanh. RangeValuePattern biểu diễn âm lượng từ 0 đến 100 cho đầu ra chung và từng phiên hiện trên trang |
| Hôm nay và thông báo | Mở bộ điều khiển, phát hoặc dừng nhạc, chuyển bài, hẹn giờ, lọc chưa đọc, im lặng và đánh dấu đã đọc |

Công cụ trợ năng có thể đọc truy vấn và kết quả thông thường. Trong chế độ chia sẻ, Bar không đưa giá trị truy vấn, danh sách kết quả hoặc đường dẫn ứng dụng ghim vào cây. Trong Clipboard và truy vấn bắt đầu bằng `clip:`, ô nhập không có ValuePattern và danh sách riêng tư không xuất hiện. Mỗi dòng thông báo dùng số thứ tự để tránh đưa nội dung vào tên truy cập. Các giới hạn này cũng làm giảm lượng thông tin người dùng trình đọc màn hình có thể nhận.

## Cơ chế

[src/access.rs](../src/access.rs) xây dựng cây khi nhận yêu cầu WM_GETOBJECT. COM chỉ giữ dữ liệu hiển thị cần thiết và định danh để kiểm tra lại thao tác. Lệnh qua hàng đợi giới hạn 16 mục và được kiểm tra lại trên luồng cửa sổ. Nếu một mục được thay thế hoặc phiên âm thanh đổi ID, lệnh cũ bị bỏ. Khi chụp vùng hoặc Bar bị ẩn, các phần tử con được thu hồi. Giao diện có thông báo thay đổi cấu trúc, giá trị và tiêu điểm. Các lệnh thực hiện bất đồng bộ, ứng dụng khách cần đợi trạng thái mới.

## Kiểm chứng trên Windows

[Máy khách UI Automation](../results/access/client.txt) chạy trong tiến trình PowerShell khác trên desktop thử nghiệm riêng. Thử nghiệm đã nhập `ws: 1`, đọc tên và tọa độ kết quả, chuyển tiêu điểm, đổi tên thành “Góc sáng tạo” và đối chiếu JSON trên đĩa. Đã kiểm tra từ chối phần tử cũ, ẩn truy vấn clipboard, lọc thư viện, nhận một sự kiện giá trị và 15 sự kiện cấu trúc. Cửa sổ thử đi từ (175,127,596,439) sang (0,0,960,1032) rồi trở lại đúng tọa độ cũ. Đọc bốn thanh âm lượng, không thay âm thanh trên máy.

Bar riêng lẻ dùng 40,48 MiB working set trước khi mở máy khách và đạt đỉnh quan sát 47,89 MiB trong lúc thử, lấy mẫu khoảng 25 ms. Phiên thử dùng --shell --snip-fixture --no-backdrop. Không tính máy khách, trình giám sát Shell, Bridge hoặc trình duyệt. Đây không phải phép đo đỉnh khi lưu hay khôi phục profile.

[75 kiểm thử Rust đạt, 11 bỏ qua](../results/access/rust.txt) gồm kiểm tra phiên âm thanh bị thay, truy vấn quá phạm vi, trang kết quả, chế độ chia sẻ, lệnh cũ có cùng nhãn. [Nhập liệu](../results/access/input.txt) và [chụp vùng](../results/access/snip.txt) cũng đã chạy lại. Chưa thử trực tiếp Narrator, NVDA, đọc từng ký tự qua TextPattern, thông báo tiêu điểm bằng giọng nói, màn hình nhiều mức DPI hoặc giao diện trợ năng bên trong cửa sổ che ảnh. Còn cần thử thay đổi âm lượng thật qua UIA trong môi trường âm thanh riêng.

## Chạy lại

Windows x64, Windows PowerShell có UIAutomationClient, Python có psutil và Pillow.

~~~powershell
cargo test --release --locked
cargo build --release --locked
New-Item -ItemType Directory -Force out/shell
Copy-Item target/release/aether-lab.exe 'out/shell/Aether Bar.exe'
python -X utf8 tools/access-test.py
python -X utf8 tools/input-test.py
python -X utf8 tools/snip-test.py
~~~
