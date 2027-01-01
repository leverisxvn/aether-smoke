# Aether Smoke Shell 0.15 · Khay tệp và phục hồi

## Chọn cách chạy

- [Aether Lite](../dist/Aether%20Lite.cmd) mở `Aether Bar.exe --tray`. Biểu tượng khay, menu và giao diện chạy chung. Dùng khi ưu tiên RAM. Nếu Bar treo, menu cũng có thể treo.
- [Aether Shell](../dist/Aether%20Shell.exe) giữ khay trong một tiến trình riêng. Nếu Bar thoát bất thường, Shell thử mở lại một lần ở chế độ phục hồi. Nếu lỗi tiếp, Shell báo lỗi và dừng. Có thể tự chạy `"Aether Shell.exe" --safe-mode`. Chế độ phục hồi dùng Compact, bỏ lấy mẫu nền, tắt chuyển động lúc khởi động, phím toàn cục và nhận thả từ Explorer.
- Chọn **Thoát Aether** trước khi đổi chế độ. Nếu một trong hai đã mở, chạy lại sẽ gửi lệnh tìm kiếm tới phiên cũ. Mở riêng Aether Bar.exe không tham số vẫn chạy độc lập như trước. Không tự chạy cùng Windows hay thay thế Explorer. Gói WindowsApp tùy chọn dành cho Bar, trình giám sát nằm ở bản portable.
- Với bản giám sát, lệnh khởi động lại, chuyển sang phục hồi hoặc thoát gửi yêu cầu đóng trước. Sau sáu giây chờ, Shell có thể buộc dừng đúng tiến trình Bar do nó tạo. Thao tác chưa lưu trong Bar có thể mất. Nếu trình giám sát tự gặp lỗi thì chưa có cơ chế phục hồi hai chiều.

Bấm trái biểu tượng để tìm kiếm. Bấm phải để chọn bảng hoặc bật phím toàn cục cho phiên này. Cũng có thể thêm `--hotkeys` vào lệnh chạy Shell hoặc Bar có `--tray`. Phím bận được đánh dấu trong menu.

| Ctrl + Alt và | Bảng |
|---|---|
| Space | Tìm kiếm |
| W | Cửa sổ |
| 1 | Bàn làm việc |
| H | Clipboard |
| N | Thông báo |
| T | Hôm nay |
| F | Tìm tệp |
| A | Trợ lý |
| Y | Khay tệp |

## Khay tệp

![Khay tệp dựng bằng Bar với dữ liệu mẫu](../results/shell/stash.png)

Kéo tài liệu hoặc thư mục vào Bar, hoặc chọn kết quả tìm tệp rồi nhấn Ctrl+Shift+Y. Trong Bar, Ctrl+Y mở khay. Gõ để lọc tên. Ctrl+V thêm đường dẫn từ clipboard. Ctrl+C đặt một tệp lên clipboard Windows, Ctrl+Shift+C đặt cả nhóm đang lọc. Dán vào Explorer để sao chép. Ctrl+1 đến Ctrl+3 gắn mục đang chọn vào bàn. Delete gỡ tham chiếu và giữ nguyên bản gốc.

Khay lưu tối đa 32 tham chiếu trên ổ cố định theo danh sách định dạng hỗ trợ. Tệp lưu được bảo vệ bằng DPAPI của tài khoản Windows trong `%LOCALAPPDATA%\AetherSmoke\stash-v1.bin`. Giới hạn dữ liệu trước mã hóa là 31.000 byte. Nếu một mục bị từ chối, cả nhóm thêm mới không được ghi. Khi không đọc được dữ liệu đã mã hóa, khay từ chối lưu đè. Chưa tự dò lại tệp đã chuyển đường dẫn.

## Kiểm chứng

Cùng bản Rust release x64, thư mục dữ liệu thử riêng. Script dùng psutil và gửi lệnh qua cửa sổ Win32. Đo sau 0,8 giây lúc khởi động. Mở tìm kiếm bằng lần chạy thứ hai, sau đó chuyển qua tám bảng. Lấy 24 mẫu WS cách nhau khoảng 10 ms sau khi nhận đúng tiêu đề mỗi bảng. WS cộng cả trang dùng chung của từng tiến trình. USS chỉ tính trang riêng. Không ép Windows cắt working set.

| Chế độ | WS đầu (MiB) | WS cao nhất trong mẫu chuyển bảng (MiB) | USS lúc mở khay (MiB) |
|---|---:|---:|---:|
| [Lite](../results/shell/lite.txt) | 33,11 | 47,63 | 18,48 |
| [Shell + Bar](../results/shell/host.txt) | 42,41 | 58,97 | 19,57 |

Một lượt mỗi chế độ, chưa đo đỉnh toàn thời gian, chưa tính tiến trình khởi chạy thứ hai hay tải web. Chênh lệch WS quan sát được 11,34 MiB. Không suy ra mức tiết kiệm RAM vật lý bằng đúng con số đó. [Eco 0.14](21-eco.md) vẫn là phép đo đa profile gần nhất, đỉnh 105,83 MiB khi tự lưu. Bản này giữ nguyên đường xử lý phiên web.

Cả hai mở đúng bảng và thoát sạch. Shell phục hồi sau khi kết thúc cưỡng bức Bar thử, trở lại chế độ thường, rồi khởi động lại thành công khi cố ý đình chỉ Bar và gửi lệnh restart (6,77 giây). [58 bài Rust đạt, 10 bỏ qua](../results/shell/rust.txt). Đã kiểm tra HDROP qua DragQueryFileW trên vùng nhớ thử, thứ tự Unicode, DPAPI, lọc tên, từ chối ghi đè dữ liệu hỏng và giữ tệp gốc. Chưa thao tác kéo thả tay, dán thực vào Explorer hay kiểm tra xung đột mọi phím trên bàn phím thật. Ảnh mẫu xuất bằng `--stream-bar --compact --frame=294 --stash-preview`, dùng tên giả và nền thử.

## Còn lại trước khi coi Shell hoàn tất

- Giảm chi phí đỉnh khi giao tiếp với trình duyệt, kiểm chứng lại Edge có tải và nhiều profile với cả hai chế độ.
- Hoàn thiện thanh ứng dụng ghim, chuyển desktop ảo, điều khiển nhanh, chụp vùng màn hình, thao tác tệp trực tiếp và cấu hình nhiều màn hình.
- Rà soát UI Automation, IME tiếng Việt, thay đổi DPI, giảm chuyển động, khôi phục khi Explorer khởi động lại và cập nhật an toàn.
- Đo thời gian khung hình, độ trễ và năng lượng khi có tải dài. Thử sử dụng tám giờ, đảo thao tác, nhận diện khi tắt màu và khi tắt chuyển động. Chưa thay thế Explorer.
