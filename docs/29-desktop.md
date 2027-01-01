# Quản lý cửa sổ · 0.21

Mở **Cửa sổ** và chọn một thẻ. Khi có ít nhất hai màn hình, bấm trái nút hai màn hình để đi tới màn hình kế, bấm phải để quay lại. Bàn phím dùng **Ctrl+Shift+→** và **Ctrl+Shift+←**. Dùng **Ctrl+Z** để hoàn tác. Thứ tự đi từ trái sang phải, rồi từ trên xuống nếu cùng tọa độ ngang, quay vòng ở hai đầu.

![Giao diện Bar với dữ liệu mô phỏng](../results/desktop/windows.png)

Với cửa sổ co giãn được, Bar chiếu từng cạnh sang vùng làm việc đích để hai ô liền kề vẫn tiếp giáp khi chia màn hình có chiều rộng lẻ. Hộp thoại kích thước cố định giữ kích thước cũ và ở lại nếu quá lớn. Bàn đã lưu và lệnh chuyển màn hình dùng chung phép tính theo [tọa độ WINDOWPLACEMENT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-windowplacement).

## Khi đổi desktop ảo

Bar dùng [IVirtualDesktopManager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager) để kiểm tra cửa sổ trước khi liệt kê, kích hoạt và áp dụng bố cục. Khi thiếu Explorer hoặc truy vấn COM lỗi, Bar dựa vào cờ ẩn của DWM. Nếu cả hai nguồn đều lỗi thì không xác định được desktop. Bar chỉ thử đưa chính nó sang desktop đang dùng khi có yêu cầu từ phím tắt hoặc khay.

Khi nhận ra desktop thay đổi, Bar bỏ bản xem trước, hủy kéo, bỏ lựa chọn cũ và yêu cầu tác vụ khôi phục dừng. Ứng dụng đã nhận lệnh mở có thể vẫn khởi động. Ba bàn lưu trên đĩa vẫn dùng chung giữa các desktop.

## Bằng chứng kiểm thử

- [UI Automation](../results/desktop/client.txt) chạy trên desktop Win32 riêng, hai màn hình. Cửa sổ mẫu đi từ (175, 127) tới (−1745, 148), hoàn tác về đúng bốn cạnh ban đầu. Lệnh chia đôi cũ gửi khi DWM ẩn cửa sổ không làm đổi tọa độ. Hiện lại cửa sổ, chia đôi và hoàn tác thành công.
- [Explorer](../results/desktop/probe.txt) xác nhận đọc được desktop của cửa sổ đang ở phía trước. Chưa kiểm chứng chuyển desktop qua Task View trong lúc khôi phục trên phiên người dùng.
- [Rust](../results/desktop/rust.txt) gồm phép thử hủy thao tác đang chờ, tọa độ âm, màn hình lẻ và cửa sổ ghim. Chạy lại với bản release đã chép vào `out/shell/Aether Bar.exe`.

~~~powershell
cargo test --release --locked
cargo test --release --locked --bin aether-lab desktop::tests::foreground_scope -- --ignored --exact
python -X utf8 tools/access-test.py --displays
~~~

Bar riêng lẻ từ 40,71 lên tối đa 48,00 MiB working set khi chạy client với nền tắt. Lấy mẫu có thể bỏ lỡ đỉnh ngắn. Xem [phép đo riêng cho phiên trình duyệt](26-sessions.md) khi tính cả Bridge và renderer.
