# Chụp vùng và thư viện ảnh · 0.18

Từ menu khay chọn chụp vùng, hoặc nhấn Ctrl+Shift+S trong Bar. Kéo chọn vùng, thả để giữ lại khung hình, sau đó kéo lên ảnh để phủ đen thông tin. Z hoặc Backspace hoàn tác từng vùng. R chọn lại, Space ẩn hoặc hiện thanh công cụ, Esc hoặc chuột phải hủy. Mất tiêu điểm cũng hủy.

- Enter hoặc C sao chép ảnh đã che. Nội dung có thể vào lịch sử clipboard của Windows.
- S ghi PNG. Y ghi PNG rồi đưa đường dẫn vào khay tệp Ctrl+Y.
- Ctrl+Shift+O mở thư viện. Gõ `shots: ` để lọc theo tên chứa ngày giờ, F5 làm mới. Enter mở, Ctrl+C sao chép tệp, Ctrl+Shift+Y đưa vào khay.
- Khi bật `--hotkeys`, Ctrl+Alt+S và Ctrl+Alt+O dùng được ngoài Bar.

![Thư viện với dữ liệu mẫu](../results/snip/history.png)

## Giới hạn và riêng tư

Chỉ lấy vùng được chọn khi thả chuột. Giới hạn 33.554.432 điểm ảnh và 64 vùng che. Ảnh lớn có thể vượt ngân sách RAM vì khung gốc cần 4 byte mỗi điểm ảnh. Không có OCR. Nội dung được bảo vệ có thể xuất hiện đen. PNG trong `%LOCALAPPDATA%\AetherSmoke\Captures` là tệp thông thường, không mã hóa. Xóa tham chiếu khỏi khay vẫn giữ ảnh trên đĩa. Chế độ chia sẻ ẩn ảnh xem trước, không xóa tệp hay tên tệp. Thư viện hiển thị tối đa 128 ảnh gần nhất, tải ảnh thu nhỏ của mục được chọn khi cần.

## Xác minh

[66 kiểm thử Rust đạt, 11 bỏ qua](../results/snip/rust.txt). [Kiểm thử tích hợp](../results/snip/overlay.txt) chạy trên desktop riêng bằng tools/snip-test.py với --shell --snip-fixture --no-backdrop. Dữ liệu điểm ảnh tổng hợp thay cho màn hình thật. Bài thử dựng và giải phóng DIB, không thay clipboard hệ thống. Kiểm tra toàn bộ 508 × 312 điểm ảnh sau hoàn tác, lưu lại tham chiếu qua khởi động, duyệt thư viện và làm mới. Working set riêng của Bar tại các mốc từ 40,20 đến 44,04 MiB. Chưa đo đỉnh liên tục, desktop nhiều DPI, clipboard thật hay tổng cùng Bridge và trình duyệt.

Nếu đang chạy phiên cũ, dùng menu thoát của Aether trước khi mở bản mới để tránh kích hoạt lại phiên cũ. Không cần thay Explorer.
