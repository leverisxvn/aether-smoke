# Aether Smoke Shell 0.27 · Windows x64

## Dùng thử

Giải nén trọn gói Core vào cùng một thư mục. Thoát phiên Aether cũ trước khi đổi chế độ. Mở lần thứ hai sẽ gọi phiên có sẵn. Core chạy độc lập với trình duyệt. Gói Sessions dành cho người cần lưu và mở lại tab.

| Chạy | Hành vi |
|---|---|
| **Aether Desktop.cmd** | Desktop trên màn hình chính, khói 3D chuyển động, Start, khay, Alt+Tab và giám sát phục hồi |
| **Aether Quiet.cmd** | Cùng bộ điều khiển và phục hồi, dùng nền khói tĩnh để tiết kiệm RAM |
| **Aether Lite.cmd** | Một tiến trình cùng Explorer. Mở Start, khay hoặc chuyển cửa sổ từ menu chuột phải trên biểu tượng Aether. Giữ Alt+Tab Windows. |
| **Aether Shell.exe** | Chạy cùng Explorer, có tiến trình giám sát. Giữ Alt+Tab Windows. |

**Trở về Windows bằng Ctrl+Alt+F10** trong Desktop hoặc Quiet. Cũng có thể bấm × ở góc trên phải hoặc nhấn Esc khi nền Desktop có focus. Chờ thao tác sao chép tệp hoàn tất trước khi thoát. Nếu phím phục hồi đang bận, Aether sẽ từ chối mở chế độ thay thế.

Hai chế độ Desktop và Quiet tạm ẩn taskbar chính nếu đang hiện. Explorer vẫn chạy. Các nút Win, taskbar phụ, chương trình mở thư mục và cấu hình đăng nhập của Windows được giữ nguyên. Khi một trong hai tiến trình Aether dừng, tiến trình còn lại yêu cầu hiện lại taskbar. Nếu cả hai cùng bị dừng khiến taskbar không tự trở lại, dùng Ctrl+Shift+Esc mở Task Manager, chọn Windows Explorer rồi chọn Restart. Nếu Explorer đã thoát, dùng Run new task với explorer.exe.

## Điều khiển

| Thao tác trong Desktop và Quiet | Cách dùng |
|---|---|
| **Start** ở góc trái dưới hoặc **Ctrl+Alt+Z** | Gõ tên, có thể bỏ dấu tiếng Việt. Phím mũi tên để chọn, Enter để mở, PgUp/PgDn hoặc cuộn để đổi trang. Ctrl+Esc cũng mở Start nếu đăng ký thành công. |
| **Khay** ở góc phải dưới hoặc **Ctrl+Alt+B** | Nhấp loa để tắt hoặc bật tiếng, cuộn để đổi 3 điểm phần trăm mỗi nấc. Kéo thanh âm lượng, thả để áp dụng hoặc Esc để hủy. |
| **Alt+Tab** | Giữ Alt và bấm Tab để duyệt. Thêm Shift để đi ngược, thả Alt để chọn hoặc bấm Esc để hủy. |
| **Ctrl+Alt+K** | Mở bộ chuyển cửa sổ bằng tay. Dùng phím mũi tên và Enter hoặc nhấp vào cửa sổ. |
| **Ctrl+Alt+G**, **Ctrl+Alt+E**, **Ctrl+Alt+Space** | Lần lượt đưa Desktop lên trước, mở Files và tìm kiếm. |

Start ưu tiên ứng dụng đã ghim và các mục vừa mở trong phiên. Danh sách lấy từ lối tắt .lnk của Start Menu cá nhân và dùng chung, tối đa 1.024 mục. Ứng dụng Store chỉ có trong AppsFolder có thể vắng mặt. Aether chỉ lấy biểu tượng trang đang xem.

Khay hiển thị âm lượng, pin khi máy báo mức pin và số thông báo Aether chưa đọc. Wi-Fi, Bluetooth, màn hình và nguồn mở đúng trang Windows Settings. Mục **Khay Windows** hiện khi Aether có thể trả lại taskbar đã ẩn. Nhấp để dùng biểu tượng của ứng dụng bên thứ ba trong 20 giây. Aether chưa trực tiếp nhận và quản lý các biểu tượng này.

Bộ chuyển hiển thị tối đa sáu cửa sổ mỗi trang. Khi có thể, DWM cung cấp hình xem trước. Trong chế độ riêng tư, Aether ẩn tiêu đề và hình xem trước. Bộ chuyển không liệt kê cửa sổ công cụ hay cửa sổ của chính Aether. Phím tắt có thể bận. Muốn giữ bộ chuyển Windows trong khi chạy Desktop, dùng lệnh sau từ thư mục vừa giải nén.

```powershell
& ".\Aether Shell.exe" --replace --native-alt-tab
```

## Khói và bộ nhớ

Desktop ưu tiên GPU Intel nếu có. D3D11 tính ánh sáng và độ che khuất trên trường mật độ ba chiều với 20 mẫu theo chiều sâu mỗi tia ở độ phân giải 640 × 360. DirectComposition phóng nền lên màn hình. Sáu vùng chữ và điều khiển cập nhật riêng ở độ phân giải màn hình. Khói phản hồi vị trí chuột và hàng đang chọn trong Start, khay. Nhịp vẽ giảm sau 1,25 giây và tạm ngừng khi chuyển sang ứng dụng khác. Các bảng dùng Win32, biểu tượng và vùng chọn khói được vẽ riêng.

Sau lần mở đầu tiên, luồng giao diện dùng lại thiết bị D3D và shader khi mở lại Desktop. Mỗi lần đóng đều tháo cây hiển thị khỏi cửa sổ. Khi GPU gặp lỗi, Desktop chuyển sang nền tính sẵn trên CPU. Có thể chạy với --replace --vapor-nvidia để ưu tiên NVIDIA. Khi cần bộ nhớ thấp nhất cho chế độ thay thế, chọn Quiet. Aether không đặt giới hạn working set của Windows.

## Kết quả

Đo thử trên Windows với Intel UHD và NVIDIA GeForce RTX 4060 Laptop. Trong bài mở lại Desktop, vùng thử là 1536 × 912. Cả ba hàng đều chạy bản Core release gồm Aether Shell và Aether Bar. Dùng desktop Win32 riêng, thư mục dữ liệu tạm và taskbar giả. Không can thiệp Explorer trong phiên đang dùng.

| Chế độ | WS sau mở | WS cao nhất lấy mẫu | USS sau mở | USS cao nhất lấy mẫu | Lần gửi khung/s | Trung vị / p95 |
|---|---:|---:|---:|---:|---:|---:|
| [Desktop Intel](../results/shell27/recovery/run.txt) | 72,68 | 80,62 | 33,11 | 35,98 | 61,5 | 15,85 / 24,03 ms |
| [Desktop NVIDIA](../results/shell27/nvidia/run.txt) | 70,95 | 81,15 | 22,64 | 27,59 | 64,0 | 15,73 / 22,57 ms |
| [Quiet](../results/shell27/static/run.txt) | 46,49 | 56,16 | 14,59 | 18,55 | — | — |

**Chưa đạt 30–50 MiB tổng working set khi chạy khói động.** Số liệu RAM dùng MiB. WS cộng bộ nhớ thường trú của hai tiến trình, có thể đếm lặp trang chung. USS cộng các trang thường trú riêng. Hai chỉ số không bao gồm toàn bộ VRAM, bộ nhớ của DWM hoặc các ứng dụng người dùng. Các đỉnh là mẫu thu được khi mở các bảng và chuyển chức năng. Lần chạy đầu khi trình điều khiển biên dịch shader có thể cao hơn.

Trong hai giây thử rê chuột, chương trình thử đọc bộ đếm sau khi DirectComposition nhận lệnh Commit. Có thể gộp khung trước khi xuất hình. Cần đo thêm bằng PresentMon hoặc ETW trên màn hình thật để kết luận về FPS, độ trễ đến màn hình và chi phí GPU. Không suy rộng số đo CPU chờ ba giây thành mức dùng thường ngày.

## Kiểm chứng

- [Chế độ thay thế](../tools/replacement-test.py) đã kiểm tra bấm Start và khay, hủy thao tác kéo âm lượng, định tuyến phím tắt, mở ba bảng, đổi hướng và hủy chuyển cửa sổ, khôi phục một trong hai cửa sổ đã thu nhỏ. Đã xác nhận cài hook và thử chuỗi phím ở cấp logic. Lệnh trong bài thử tích hợp gửi trực tiếp tới cửa sổ. Chưa thử phím vật lý, ứng dụng toàn màn hình hay ứng dụng chạy quyền cao. Chưa kiểm tra bằng cách thay đổi âm lượng thật.
- Trong cùng bài thử, taskbar giả trở lại sau 0,06 giây khi thoát, 0,04 giây khi Bar dừng đột ngột, 1,08 giây khi tiến trình giám sát dừng và 7,69 giây khi Bar bị treo. Chưa thử kết thúc đồng thời cả hai tiến trình.
- [Mở lại 20 vòng](../results/shell27/reopen.txt) trên bản phát triển sau khi sửa vòng đời thiết bị. Mỗi vòng mở Desktop, gọi widget, Files, tìm kiếm rồi đóng. Từ vòng 10 đến 20, USS của Lite ở khoảng 46–47 MiB. Trên bản cuối, [Lite](../results/shell27/lite/run.txt) và [Shell chạy cùng Explorer](../results/shell27/shell/run.txt) đều qua năm vòng. Đã thử giữ chuột trên mục taskbar, rời khỏi vùng chọn rồi quay lại và thả để khôi phục cửa sổ. Đỉnh WS lấy mẫu trong hai bài này lần lượt là 83,17 và 91,74 MiB.
- [Core](../results/shell27/Core.txt) qua 87 kiểm thử, [Sessions](../results/shell27/Sessions.txt) qua 90. Mỗi cấu hình bỏ qua 12 bài được đánh dấu ignored. Cả hai qua Clippy với cảnh báo là lỗi. [Kiểm tra UI Automation](../results/shell27/access.txt) áp dụng cho Bar, chưa kiểm tra trình đọc màn hình đối với ba bảng mới.
- Ảnh [Desktop](../results/shell27/desktop.png), [Start](../results/shell27/start.png) và [khay](../results/shell27/tray.png) do chính renderer xuất với dữ liệu mẫu. Khói được tính lúc chạy. Thay thời gian và vị trí chuột đều làm thay đổi kết quả shader.

## Chạy lại

Từ thư mục dự án, dùng Python có psutil và Rust MSVC. Thư mục out/shell chứa bản sao hai tệp vừa biên dịch để thử. Chạy lần lượt từng bài do các tiến trình dùng chung cơ chế một phiên.

```powershell
cargo build --release --locked
New-Item -ItemType Directory -Force -Path out/shell
Copy-Item target/release/aether-lab.exe 'out/shell/Aether Bar.exe'
Copy-Item target/release/aether-shell.exe 'out/shell/Aether Shell.exe'
python -X utf8 tools/isolated-multi.py --replace-test
python -X utf8 tools/isolated-multi.py --replace-test --static-desktop
python -X utf8 tools/isolated-multi.py --replace-test --vapor-nvidia
python -X utf8 tools/isolated-multi.py --shell-test --tray --stress
python -X utf8 tools/isolated-multi.py --shell-test
```
