# Core 0.23 · Shell native

Giải nén gói Core. Mở **Aether Lite.cmd** để chạy một tiến trình, hoặc **Aether Shell.exe** để thêm giám sát và khôi phục. Chỉ chạy một chế độ. Bar dựng giao diện bằng Rust, Direct3D và DirectComposition. Mở Lab bằng `& '.\Aether Bar.exe' --lab`.

Core không biên dịch trình điều phối phiên web và không đóng gói Bridge hay tiện ích. Người dùng vẫn có thể chủ động mở URL, khởi chạy ứng dụng trình duyệt đã gắn vào bàn hoặc tiếp tục dùng trình duyệt đang mở. Những liên kết profile đã lưu không được dùng để khôi phục trong Core. Xóa một bàn vẫn gỡ liên kết của bàn đó. Cài Core không gỡ tiện ích đã có trong trình duyệt.

Để lưu nhóm tab, dùng gói Sessions riêng. Giữ nguyên đường dẫn tiện ích đã liên kết khi cập nhật. Với cài mới, chạy `pwsh -NoProfile -File .\Register-Browser.ps1` từ thư mục Sessions và nạp Aether Sessions Eco. Xem [hướng dẫn sử dụng](30-eco.md).

## Tìm tệp

Trong Bar nhấn Ctrl+F. Giữ tiền tố `file:` rồi gõ nội dung cần tìm.

| Ví dụ | Phạm vi |
|---|---|
| `ext:pdf de cuong` | PDF khớp Đề cương |
| `in:studio type:image age:7d` | Ảnh sửa trong bảy ngày qua, đường dẫn thư mục chứa Studio |
| `type:folder` | Thư mục |
| `type:audio`, `type:video`, `type:doc` | Nhạc, video hoặc tài liệu |

Kết quả xếp theo độ khớp, ưu tiên mới sửa khi bằng điểm. Tuổi tệp tính từ lúc sửa. Enter mở mục, Ctrl+Enter mở thư mục cha qua Windows, Ctrl+C chép đường dẫn, F5 quét lại. Giới hạn quét 24.000 mục, lưu tối đa 8.000, hiển thị tối đa 60. Chỉ mục nằm trong bộ nhớ, giới hạn ở các thư mục cá nhân được hỗ trợ và bỏ qua tệp ẩn, hệ thống, điểm chuyển hướng. Dữ liệu mẫu trong hình dùng trình dựng của Bar.

![Tìm tài liệu](../results/core/files.png)

## Kiểm thử

Trên desktop Win32 riêng không có Shell_TrayWnd, [Lite](../results/core/lite/run.txt) khởi động 40,94 MiB, cao nhất 48,16 MiB. [Shell và Bar](../results/core/shell/run.txt) khởi động 48,34 MiB, cao nhất 56,28 MiB. Đo working set khi mở chín chế độ, loại tiến trình kiểm thử. Có thể đếm lặp trang chia sẻ và bỏ sót đỉnh ngắn. Không quan sát thấy Bridge, Chrome, Edge hoặc WebView2 trong cây tiến trình khi lấy mẫu. Bản giám sát phục hồi khi tiến trình con bị dừng hoặc treo. [Kiểm tra UI Automation riêng](../results/core/client.txt) tắt nền và chỉ đo Bar.

Không cần khay Explorer để khởi động. Khi nhận TaskbarCreated, host thử thêm lại biểu tượng. Chưa thử khởi động lại Explorer thật. Duyệt thư mục vẫn dựa vào Windows. Bản này chưa đăng ký thay thế shell đăng nhập, chưa thay thế toàn bộ trình quản lý tệp hay taskbar.

## Phát hành

Chạy `python tools/package.py` ở gốc dự án. Phiên bản lấy từ Cargo.toml và phải khớp manifest tiện ích. Script build Sessions rồi Core, kiểm tra từng tệp nén, xác thực SHA-256 trước khi dọn ZIP phiên bản cũ còn khớp checksum. Từ 0.23 chỉ xóa bản sao chương trình cũ khớp byte trong ZIP và giữ thư mục Sessions có đăng ký Bridge. Thư mục tiện ích đã giải nén được giữ lại để tránh làm mất liên kết. Giữ cache build với `--keep-cache`, mặc định dọn target sau khi phát hành. Thử chính sách giữ tệp bằng `python tools/test-release.py`. Gói tải chỉ chứa chương trình và tệp chạy cần thiết. Mã nguồn và bằng chứng kiểm thử nằm trong dự án.
