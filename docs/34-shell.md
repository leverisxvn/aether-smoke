# Aether Smoke Shell 0.26 · Bản thử nghiệm

## Chọn chế độ

Thoát Aether đang chạy trước khi đổi chế độ. Hai lần mở cùng lúc sẽ kích hoạt phiên có sẵn. Giải nén trọn gói Core trong cùng một thư mục. Không cần cài trình duyệt.

| Tệp chạy | Phạm vi | Cách thoát |
|---|---|---|
| Aether Lite.cmd | Bar một tiến trình, mở Desktop theo yêu cầu | Menu khay hệ thống |
| Aether Shell.exe | Bar có tiến trình giám sát, giữ Explorer | Menu khay hệ thống |
| Aether Desktop.cmd | Shell.exe --replace, Bar compact, Desktop toàn màn hình chính, tạm ẩn taskbar chính nếu đang hiện | Ctrl+Alt+F10, nút × của Desktop hoặc Esc khi Desktop có focus |

Chế độ trong phiên dùng được khi Explorer đang chạy. Không dừng Explorer, không đổi Winlogon, không đăng ký tự khởi động và không ghi lại bố cục desktop Windows. Taskbar phụ, phím Win và liên kết mở thư mục mặc định vẫn thuộc Windows. Khay hệ thống Windows tạm ẩn theo taskbar. Nếu Explorer tự chạy lại, Aether không ép ẩn taskbar của tiến trình mới.

### Khôi phục

Supervisor đăng ký Ctrl+Alt+F10 trước khi tạo Bar. Nếu phím đã bận, chế độ thay thế không khởi chạy. Chỉ ẩn taskbar sau khi mở Desktop. Khi Bar dừng, supervisor yêu cầu hiện lại cửa sổ taskbar đã nhận diện. Khi supervisor mất, Desktop kiểm tra chủ sở hữu sau mỗi hai giây rồi thoát và trả lại taskbar. Bốn lần kiểm tra liên tiếp không nhận phản hồi sẽ kết thúc Bar của phiên thử nghiệm. Khi thoát, âm thanh, file và ứng dụng bên ngoài vẫn do Windows quản lý. Không thoát giữa lúc đang chép tệp.

Nếu cả hai tiến trình bị kết thúc đồng thời, không còn tiến trình để hoàn tác. Dùng Ctrl+Shift+Esc mở Task Manager, chọn Windows Explorer và Restart. Nếu chưa có Explorer, dùng Run new task với explorer.exe. Lưu tài liệu trước khi đăng xuất. Chế độ phiên không thay đổi lần đăng nhập sau.

### Chạy khi đăng nhập

Aether Shell.exe --login là điểm vào thử nghiệm cho môi trường không có shell Windows. Khi khởi động mà không có shell, nhánh dự phòng yêu cầu chạy explorer.exe từ thư mục Windows khi Aether thoát hoặc gặp lỗi. Chưa kiểm tra đăng nhập thật hay việc Windows khởi tạo lại đầy đủ shell. Nhánh này không tự gỡ chính sách đăng nhập. Không triển khai trên tài khoản chính. Với máy thử được quản trị, dùng thư mục cài đặt ổn định ngoài dist, có tài khoản quản trị dự phòng, và gỡ chính sách Custom User Interface để khôi phục lần đăng nhập sau. Kiểm tra [CustomShell](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-winlogon#customshell) và [Shell Launcher](https://learn.microsoft.com/en-us/windows/configuration/shell-launcher/) theo phiên bản Windows. Máy thử Windows Home dùng chế độ phiên.

## Làm việc từ Desktop

- Gõ trên nền Desktop để mở tìm kiếm. Nhấp phải nền để mở trình khởi chạy, tệp Desktop, workspace, cửa sổ, clipboard, chụp vùng và điều khiển.
- Nhấp vào cửa sổ trên taskbar Aether để khôi phục. Nhấp giữa để thu nhỏ. Nhấp phải để xếp trái, phải, phóng to hoặc thu nhỏ. Ctrl+Z khi Desktop có focus hoàn tác bố cục. Thanh hiển thị tối đa năm cửa sổ, phần Cửa sổ có danh sách đầy đủ.
- Trong chế độ thay thế, dùng Ctrl+Alt+G để đưa Desktop ra trước, Ctrl+Alt+Space tìm kiếm, Ctrl+Alt+E duyệt tệp, Ctrl+Alt+W cửa sổ, Ctrl+Alt+Q điều khiển, Ctrl+Alt+S chụp vùng. Các phím phụ thuộc khả năng đăng ký của Windows.
- Khói nền dùng 24 bước lấy mẫu dọc tia nhìn trong trường mật độ ba chiều, tích lũy ánh sáng và độ truyền qua. Mỗi mẫu đủ đậm có hai mẫu che sáng. Một luồng CPU tính nền một lần rồi thoát, lưu kết quả 768 × 432 ở 8 bit. Nền tĩnh. Khi trỏ vào icon, vùng khói nhỏ dùng sáu lớp theo chiều sâu và chuyển động theo độ hội tụ. Đây là mô hình tán xạ gần đúng, chưa mô phỏng động lực học chất lưu toàn màn hình.

## Aether Files

Ctrl+C/V và kéo vào một thư mục cùng trang hỗ trợ cả cây thư mục. Để xuất, chọn nhóm bằng Ctrl+nhấp, giữ chuột trái trên mục đã chọn rồi kéo ra khỏi biên Bar tới ứng dụng nhận dữ liệu Shell Windows. Aether chỉ đề nghị sao chép. Thao tác bên ngoài do ứng dụng đích quản lý, Ctrl+Z trong Aether không đảo ngược thao tác của ứng dụng khác.

Chép nội bộ giữ cả thư mục rỗng, bỏ qua thùng rác ẩn của Aether, từ chối đường dẫn không hợp lệ, junction, symlink, sao chép vào chính cây nguồn và đích trùng tên. Tối đa 96 cấp con. Thư mục tạm .AetherCopy-* ở đích được đổi tên khi hoàn tất. Nếu mất điện hoặc lỗi giữa chừng, phần đã chép có thể còn ở đây. Kiểm tra trước khi dọn. Không bảo toàn mọi ACL và thuộc tính thư mục. Ctrl+Z kiểm tra cây theo tên, kích thước và mốc thời gian rồi chuyển bản sao vào thùng rác riêng. Đây không phải xác minh nội dung từng byte.

## Kết quả kiểm thử

[Nhật ký thay thế](../results/shell26/recovery/run.txt) chạy bằng tools/isolated-multi.py --replace-test trên desktop Win32 riêng. Cửa sổ Shell_TrayWnd là cửa sổ thử do Python tạo. Trình kiểm thử nhận diện đúng tiến trình con, gửi lệnh và kiểm tra taskbar hiện lại cùng lúc cả hai tiến trình thử đã thoát. Không đóng Explorer của tài khoản. Lệnh thoát được gửi qua WM_HOTKEY, chưa thử tổ hợp phím vật lý.

| Tình huống | Thời gian trong lần đo cuối |
|---|---:|
| Thoát theo yêu cầu | 0,04 s |
| Dừng Bar đột ngột | 0,04 s |
| Dừng supervisor đột ngột | 1,25 s |
| Treo Bar | 7,72 s |

| Chế độ Core | Ban đầu | Đỉnh lấy mẫu |
|---|---:|---:|
| Thay thế compact | 45,99 MiB | 52,34 MiB |
| [Lite](../results/shell26/lite/run.txt) | 45,76 MiB | 54,32 MiB |
| [Giám sát thông thường](../results/shell26/shell/run.txt) | 53,55 MiB | 60,72 MiB |

Đo tổng working set của Aether, có thể đếm trùng trang chia sẻ, không tính DWM, Explorer còn chạy, GPU hay ứng dụng đích. Không ép working set. Chế độ thay thế lấy mẫu khoảng 20 ms khi chuyển 9 trang, không gồm tìm kiếm tệp toàn máy hay chép thư mục lớn. Lite và giám sát thường dùng chuỗi khác gồm tìm tệp, 3 lần mở Desktop và gõ tìm kiếm. Không dùng chênh lệch giữa các hàng để suy ra mức tiết kiệm của một tính năng. CPU nhàn rỗi ở chế độ thay thế là 0,078% toàn máy trong 3 giây, chưa phải phép đo dài hạn.

Bộ kiểm thử [Core](../results/shell26/Core.txt) qua 84 bài, [Sessions](../results/shell26/Sessions.txt) qua 87 bài, bỏ qua 12 bài mỗi cấu hình. Clippy chạy với -D warnings. [UI Automation](../results/shell26/access.txt) chạy một màn hình, kiểm tra sắp xếp và hoàn tác, clipboard, điều khiển, lọc Files và lưu tên workspace. Không có màn hình thứ hai trong lượt này. Một lần thử nhấp taskbar bị timeout khi luồng tạo cửa sổ thử đang ngủ. Sau khi sửa trình kiểm thử để xử lý thông điệp trong lúc chờ, thao tác khôi phục và thu nhỏ qua cả hai chế độ. Chưa kiểm thử tay toàn bộ menu chuột phải.

Bài copy_nested_undo_and_export dùng thư mục tạm, kiểm tra chống tự sao chép, đích trùng, thư mục rỗng, từ chối hoàn tác sau khi thêm tệp và nhận đủ hai đường dẫn dưới dạng CF_HDROP. Chưa thả vào ứng dụng ngoài bằng chuột thật. [Ảnh mẫu](../results/shell26/desktop.png) xuất từ renderer với các cửa sổ và số liệu giả lập.
