# Aether Smoke Shell 0.25 · Windows x64

Chạy **dist/0.25.0/Core/Aether Lite.cmd** để dùng một tiến trình. Chạy **Aether Shell.exe** nếu cần Aether Recovery theo dõi và khởi động lại Bar. Hai chế độ dùng cùng giao diện. Không cần cài extension.

## Aether Desktop và Aether Surface

Chọn **Aether Desktop** từ menu chuột phải của biểu tượng Aether trong khay. Ctrl+G hoạt động khi Bar có focus. Ctrl+Alt+G chỉ hoạt động khi đã bật phím tắt toàn cục và đăng ký thành công. Nút × ở góc phải hoặc Esc khi Desktop có focus sẽ đóng bề mặt này.

Đây là cửa sổ Win32 trong vùng làm việc của một màn hình, có thể mở lại từ khay. Explorer, taskbar Windows và cấu hình đăng nhập được giữ nguyên. Sáu biểu tượng là lối tắt cố định. **Desktop** mở thư mục Desktop thật trong Files. Đồng hồ mở Hôm nay. Widget RAM hiển thị phần trăm bộ nhớ **toàn máy** và mở Aether Control.

Nền được tính khi mở bằng trường nhiễu biến dạng qua ba vùng xoáy và bốn lớp mật độ. Giữ 768 × 432 mẫu 8 bit, khoảng 324 KiB. Hover trên lối tắt làm khói tụ lại và nâng biểu tượng, rời chuột làm tan khói. Bộ đếm hoạt ảnh dừng khi mật độ đạt đích. Đồng hồ và RAM lấy mẫu 10 giây một lần. Render Desktop dùng GDI, riêng Bar giữ đường dựng hình hiện có. Đây là trường 2D, chưa có tán xạ thể tích 3D trên toàn Desktop.

## Aether Bar, Window và Control

Thanh trên mở tìm kiếm, cửa sổ, thông báo và điều khiển. Hàng phía dưới hiển thị tối đa năm cửa sổ của desktop hiện tại, làm mới theo sự kiện. Chọn để đưa cửa sổ lên trước. Dấu gạch biểu thị trạng thái thu nhỏ. Kiểm tra lại HWND, tiến trình và luồng trước khi kích hoạt. Mở **Cửa sổ** để xem thêm và xếp cửa sổ. Chế độ riêng tư thay tiêu đề bằng nhãn chung.

## Aether Files

| Thao tác | Cách dùng |
|---|---|
| Duyệt | Ctrl+E mở ổ đĩa, Ctrl+D mở Desktop, F4 về thư mục cha, F5 tải lại |
| Chọn | Ctrl+nhấp hoặc Ctrl+Space để bật tắt từng mục, Shift+nhấp để chọn đoạn sau khi đã chọn mốc, Ctrl+A khi ô lọc trống chọn tất cả kết quả hiện có |
| Chép | Kéo một tệp hoặc nhóm tệp vào một thư mục cùng trang. Có thể dùng Ctrl+C và Ctrl+V giữa các thư mục |
| Nhận từ Explorer | Thả vào Files rồi Ctrl+V để xác nhận sao chép |
| Di chuyển | Ctrl+X rồi Ctrl+V. Tạo thư mục bằng Ctrl+N, đổi tên bằng F2 |
| Xóa có thể khôi phục | Delete khi ô lọc trống chuyển các mục vào thư mục ẩn .AetherTrash trong thư mục gốc của chúng |
| Khôi phục | Ctrl+B hoặc biểu tượng thùng rác trong thư mục hiện tại. Chọn một hoặc nhiều mục rồi Enter. F4 quay lại. Ctrl+R ở thư mục gốc lấy lại đợt gần nhất |
| Hoàn tác | Ctrl+Z trong thư mục thường. Lưu 16 nhóm thao tác gần nhất của phiên Files |

Thùng rác của Aether độc lập với Recycle Bin Windows. Các tệp này vẫn chiếm dung lượng, đi cùng thư mục cha và có thể được đồng bộ nếu thư mục đó được đồng bộ. Không tự động xóa vĩnh viễn. Mất thư mục cha có thể mất cả bản trong thùng rác. Hoàn tác chép chuyển bản sao vào thùng rác tại đích. Kiểm tra thời gian tạo, lần ghi cuối và kích thước trước khi hoàn tác. Thư mục vừa tạo phải còn trống. Khi xung đột, thao tác theo từng mục, giữ nguyên tệp trùng tên và báo số mục bỏ qua.

Hỗ trợ đường dẫn ổ cục bộ cố định, bỏ qua liên kết chuyển hướng. Chép áp dụng cho tệp thường. Chưa có chép cây thư mục, kéo ra ứng dụng ngoài hay thùng rác tổng hợp mọi ổ. Giới hạn 8.000 mục mỗi lượt duyệt. Lịch sử hoàn tác trong RAM kết thúc khi thoát. Dữ liệu trong thùng rác vẫn có thể duyệt sau khi mở lại.

## Kiểm thử bản dựng

Chạy trên desktop Win32 cô lập, vùng làm việc 1920 × 1032. Đo tổng working set của các tiến trình Aether bằng psutil. Bản giám sát cộng working set của Shell và Bar nên có thể đếm trùng trang chia sẻ. Không ép Windows thu hồi RAM. Cột cuối là đỉnh lấy mẫu khi gọi các trang, chưa bao gồm mọi đỉnh tức thời, chi phí DWM hay GPU.

| Chế độ | Khởi động | Desktop + Files, 3 vòng | Đỉnh lấy mẫu |
|---|---:|---:|---:|
| [Lite](../results/desktop25/lite/run.txt) | 40,91 MiB | 49,09–49,69 MiB | 50,32 MiB |
| [Có Recovery](../results/desktop25/shell/run.txt) | 47,85 MiB | 56,85–57,54 MiB | 58,54 MiB |

[UI Automation](../results/desktop25/access.txt) đo Bar riêng ở đỉnh 50,86 MiB khi kiểm thử hai màn hình. Kiểm tra chọn nhiều mục và thao tác tệp dùng thư mục tạm trong bài batch_roundtrip. Bài này gọi trực tiếp bộ xử lý kéo thả, chưa đo kéo bằng chuột thực từ Explorer. Ảnh [Desktop](../results/desktop25/desktop.png) và [Files](../results/desktop25/folder.png) được xuất từ renderer với dữ liệu giả lập.

[Core](../results/desktop25/Core.txt) đạt 83 bài, [Sessions](../results/desktop25/Sessions.txt) đạt 86 bài, mỗi cấu hình bỏ qua 12 bài đánh dấu ignored. Có thể chạy lại bài shell bằng cách chép hai exe Core vào out/shell và chạy tools/isolated-multi.py --shell-test --tray cho Lite, bỏ --tray cho bản có Recovery. Cần Python và psutil.
