# Aether Smoke 0.28 · Thiết lập Windows x64

Aether dùng nhân, trình điều khiển và nền tảng ứng dụng của Windows đang có. Bản này cài Desktop, Bar, Files và bộ giám sát phục hồi cho tài khoản hiện tại. Bộ cài không thay thế nhân Windows, tạo ISO, gỡ thành phần hệ thống hoặc thay đổi dịch vụ bảo mật.

## Chọn cách dùng

**Dùng thử trước** bằng cách giải nén gói Core rồi mở Aether Desktop.cmd. Nhấn **Ctrl+Alt+F10** để trả lại taskbar. Aether Quiet.cmd dùng khói tĩnh. Aether Lite.cmd chỉ mở Bar cùng Explorer. Thoát phiên cũ trước khi đổi chế độ. Hồ sơ Desktop dùng chung giữa bản di động và bản đã cài trong cùng tài khoản.

**Cài trực tiếp** bằng Aether-Smoke-0.28.0-Setup.exe, bản Windows x64 có .NET Framework và WPF. Bộ cài kiểm tra build tối thiểu 19044 và dung lượng ổ đích, hoạt động với tài khoản hiện tại. Đóng mọi phiên Aether trước khi bắt đầu. Đây là bản thử nghiệm chưa ký số. Không cần tắt tính năng bảo vệ Windows để dùng Aether. Nếu máy chặn bộ cài, dừng và kiểm tra nguồn gốc tệp.

1. Chọn **Sương**, **Tĩnh** hoặc **Than**. Hình trong bộ cài được xuất từ renderer với dữ liệu mẫu. Khói trên Desktop chạy bằng shader hoặc tính tĩnh theo chế độ đã chọn.
2. Chọn **GPU thích ứng**, **GPU tiết kiệm** hoặc **Khói tĩnh**. GPU tiết kiệm hạ nhịp cập nhật. Chọn khói tĩnh nếu bộ nhớ là ưu tiên chính.
3. Tích các thay đổi muốn dùng trong **Tích hợp với Windows**. Tất cả các thay đổi tùy chọn đều tắt mặc định. Xem lại danh sách rồi bấm **Cài đặt**.
4. Chọn **Mở Desktop** hoặc mở **Aether Smoke** từ Start Menu sau. **Aether Lite** giữ taskbar và Alt+Tab của Windows.

**Cài qua AME Wizard** là đường thử nghiệm dành cho máy ảo hoặc tài khoản thử. Giữ bản Setup.exe cùng phiên bản để hoàn tác. Dùng [AME Wizard](https://amelabs.net/), chọn tệp Aether-Smoke-0.28.0-Playbook.apbx, chọn chế độ chuyển động, rồi hoàn tất cửa sổ Aether Setup. Chỉ dùng một cách cài cho một tài khoản. Playbook không được AME xác minh. Bản này cần phiên Windows có giao diện tương tác. Chưa dùng được để tích hợp vào ISO hoặc chạy cài đặt tự động không người giám sát.

## Desktop

| Vùng | Thao tác |
|---|---|
| Aether góc trái trên | Nhấp để mở Start. Gõ tên ứng dụng có hoặc không dấu, dùng mũi tên, Enter hoặc Esc. |
| Cụm nhạc ở giữa | Nhấp tên để yêu cầu đọc phiên media Windows và mở Hôm nay. Dùng ba nút trước, phát hoặc tạm dừng và tiếp theo. Trong Core, kết nối media được trì hoãn đến khi cần. |
| Khay phía phải | Loa, pin, thông báo và nút thoát. Mở khay để kéo âm lượng. Khay Windows trả taskbar chính trong 20 giây nếu Aether đã ẩn nó. |
| Đồng hồ và vòng trạng thái | Nhấp đồng hồ để mở Hôm nay, nhấp vòng bộ nhớ để mở Điều khiển. Vòng bộ nhớ là RAM hệ thống. Nhấp Tập trung để bắt đầu 25 phút, tạm dừng, tiếp tục hoặc xác nhận khi hết giờ. |
| Sương, Tĩnh, Than | Đổi ngay cảnh khói, vị trí đồng hồ, sắc độ và mặc định của dock, widget. Lựa chọn hiệu năng được giữ riêng. Nhấp phải nền để đổi kích thước dock, hiệu ứng phóng to và hiện hoặc ẩn cặp widget. |
| Dock | Chín thao tác nhanh và tối đa năm cửa sổ gần đầu danh sách. Rê chuột để xem nhãn. Giữ trên cửa sổ khoảng 330 ms để yêu cầu hình xem trước DWM. Nhấp để kích hoạt, nhấp giữa để thu nhỏ, nhấp phải để xếp cửa sổ. Ctrl+Z hoàn tác bố cục. |
| Chuyển cửa sổ | Alt+Tab, Shift để đảo chiều, Esc để hủy. Ctrl+Alt+K mở thủ công. Có thể giữ Alt+Tab Windows khi cài đặt. |
| Phím tắt Desktop | Ctrl+Alt+Z mở Start, B mở khay, G đưa Desktop lên trước, E mở Files, Space tìm kiếm. Tất cả các phím này dùng cùng Ctrl+Alt và tùy thuộc khả năng đăng ký của Windows. |

## Phạm vi thay đổi và hoàn tác

- Hai tệp chạy được cài vào `%LOCALAPPDATA%\AetherSmoke\Core`. Hai lối tắt vào Start Menu của tài khoản. Khi chọn tự mở, một lối tắt bổ sung vào thư mục Startup cá nhân. Chương trình không ghi đè Winlogon. Desktop chỉ tạm ẩn taskbar chính. Explorer và phím Win vẫn thuộc Windows.
- Có thể chọn riêng nền tối của ứng dụng, nền tối Windows, tắt hiệu ứng trong suốt, hiện đuôi tệp và mở Explorer ở This PC. Các thay đổi này nằm trong HKCU, có thể cần đăng nhập lại và phụ thuộc build Windows.
- Hai tùy chọn chuyển động dùng SystemParametersInfoW, gồm giảm hoạt ảnh vùng nội dung của Windows và kéo khung thay cho toàn bộ cửa sổ. Thiết lập khói của Aether độc lập.
- Tùy chọn **Thêm Aether Files vào menu thư mục** tạo mục riêng trong HKCU\Software\Classes\Directory\shell. Trên Windows 11, thử **Hiển thị thêm tùy chọn** ở menu chuột phải. Chỉ hỗ trợ thư mục trên ổ cục bộ cố định. Mục này khởi chạy cửa sổ Files bằng một tiến trình riêng, thoát sau khi đóng bảng. Không đổi ứng dụng mở thư mục mặc định.
- Trước khi ghi, Setup tạo `Core\install-v1.json` chứa giá trị cũ, giá trị dự kiến và mã băm tệp. Hồ sơ Desktop lưu trong `%LOCALAPPDATA%\AetherSmoke\desktop-v1.json`. Không xóa bản ghi khi còn cần hoàn tác.
- **Để gỡ**, chờ tác vụ tệp hoàn tất, nhấn Ctrl+Alt+F10, thoát cả Lite nếu đang chạy và mở lại đúng bản Setup.exe. Chọn **Gỡ và khôi phục**. Nếu lần cài trước bị gián đoạn, dùng cùng thao tác. Cài phiên bản mới sau khi gỡ bản cũ. Bộ cài giữ các giá trị đã được đổi sau khi cài. Nếu hồ sơ Desktop đã thay đổi, bản cũ trước cài đặt được giữ dưới dạng .bak nếu có. Workspace và tài liệu cá nhân được giữ lại.
- Nếu cả hai tiến trình bị kết thúc cùng lúc khiến taskbar không trở lại, dùng Ctrl+Shift+Esc để mở Task Manager và khởi động lại Windows Explorer. Nếu Explorer đã thoát, mở tác vụ mới explorer.exe. Ctrl+Alt+F10 chỉ kết thúc phiên Desktop. Những tùy chọn cài đặt còn lưu cho tới khi gỡ.

## Kết quả

Đo trên máy phát triển Windows 11 build 26300. Shell và Bar là Rust Win32. Trình thiết lập C# WPF dùng .NET Framework có sẵn trên máy thử, đóng sau khi cài. Bản Core không cần trình duyệt hoặc dịch vụ thường trú của bộ cài.

| Chế độ | WS sau mở | Đỉnh WS | Đỉnh USS | Lệnh gửi khung/s | Khoảng cách trung vị / p95 |
|---|---:|---:|---:|---:|---:|
| [Intel UHD](../results/os28/recovery/run.txt) | 73,21 | 81,86 | 37,13 | 62,5 | 15,83 / 22,49 ms |
| [NVIDIA](../results/os28/nvidia/run.txt) | 78,18 | 88,29 | 31,04 | 61,0 | 15,61 / 24,03 ms |
| [GPU tiết kiệm](../results/os28/eco/run.txt) | 72,94 | 80,48 | 35,81 | 22,0 | 47,00 / 49,92 ms |
| [Khói tĩnh](../results/os28/static/run.txt) | 46,37 | 56,14 | 18,45 | — | — |

RAM tính bằng MiB. Cộng working set (WS) của Shell và Bar có thể đếm lặp trang dùng chung. USS cộng các trang riêng đang nằm trong RAM. Đỉnh là mẫu cao nhất khi chuyển chức năng, không bao gồm trình thiết lập, tiến trình Files mở thêm từ Explorer, DWM hay toàn bộ bộ nhớ GPU. Không có giới hạn working set cưỡng bức. Mục tiêu tổng 30–50 MiB vẫn chưa đạt. Chế độ tiết kiệm giảm nhịp gửi khung, chưa có số đo điện năng hoặc mức sử dụng GPU để kết luận tiết kiệm bao nhiêu.

Trong hai giây rê chuột mô phỏng, đếm lệnh Commit thành công. Đây là nhịp gửi của ứng dụng. FPS thực tế và độ trễ đến màn hình còn cần đo riêng. Trong [20 vòng mở Desktop ở Lite](../results/os28/reopen/run.txt), USS vòng đầu 37,70 MiB và vòng cuối 39,17 MiB. Đỉnh WS 79,96 MiB.

**Phục hồi** trên desktop Win32 tách biệt với taskbar giả mất 0,04 giây khi thoát, 0,04 giây khi Bar dừng, 1,10 giây khi tiến trình giám sát dừng và 7,65 giây khi Bar bị treo. Chưa thử đăng nhập lại trên máy chính hoặc ngắt nguồn khi đang cài.

**Bộ cài** đã qua [thử nghiệm trong thư mục và nhánh registry tạm](../results/os28/setup-test.txt) với lối tắt thật, cài lỗi giữa chừng, khôi phục, sửa sau khi cài và gỡ. Mô phỏng hai lệnh SPI trong bài thử để giữ nguyên tùy chọn thật. Đã kiểm tra cấu trúc XML, YAML, ánh xạ ba chế độ, giải nén và so sánh tệp nhị phân. Chưa chạy AME Wizard hoặc cài thật vào hồ sơ hàng ngày. [Shell](../results/os28/shell/run.txt) thử riêng tham số thư mục Unicode có dấu và ký tự & cùng trường hợp URL. Chưa kiểm thử nhấp menu Explorer thật, phím vật lý hay mọi build Windows liệt kê.

[Core](../results/os28/Core.txt) qua 89 kiểm thử. [Sessions](../results/os28/Sessions.txt) qua 92. Mỗi cấu hình có 12 bài đánh dấu bỏ qua. Clippy với cảnh báo là lỗi chạy cho cả hai. [UI Automation](../results/os28/access.txt) kiểm tra Bar, chưa bao phủ hết dock và wizard.

## Kiến trúc và tài liệu

[Quy trình ReviOS](https://www.revi.cc/docs/playbook/install) là tham chiếu cho đường cài trên Windows hiện hữu. Aether có Playbook độc lập và không sử dụng cấu hình của ReviOS. [ISO injection](https://revi.cc/docs/playbook/iso) là hạng mục riêng. Chưa đưa thay đổi offline vào bản này.

Cấu hình dùng [cấu trúc Playbook](https://docs.amelabs.net/creating_playbooks.html), [RadioPage](https://docs.amelabs.net/developers/features/pages/radiopage.html) và [hành động run](https://docs.amelabs.net/developers/actions/Run.html) với tài khoản hiện tại. Xem [bộ cài](../setup/Engine.cs), [thiết lập AME](../setup/playbook.conf), [ánh xạ hành động](../setup/Configuration/main.yml), [API Windows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow) và [phân tích video Familiar](37-familiar.md).

Dựng cả hai ZIP, EXE và APBX bằng `python -X utf8 tools/package.py` trên máy Windows x64 có Rust MSVC, Windows SDK, GPU D3D11, .NET Framework 4.x với WPF, 7-Zip, PowerShell 7, Python, PyYAML và Pillow. Bản dựng xuất lại hình xem trước bằng renderer, kiểm tra tệp sau đóng gói rồi dọn cache. Bài thử tích hợp cần psutil và hai tệp vừa dựng ở out/shell. Chạy lần lượt các lệnh sau.

```powershell
python -X utf8 tools/isolated-multi.py --replace-test
python -X utf8 tools/isolated-multi.py --replace-test --eco-profile
python -X utf8 tools/isolated-multi.py --replace-test --vapor-nvidia
python -X utf8 tools/isolated-multi.py --replace-test --static-desktop
python -X utf8 tools/isolated-multi.py --shell-test --tray --stress
python -X utf8 tools/isolated-multi.py --shell-test
python -X utf8 tools/access-test.py
```
