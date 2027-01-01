# Aether Smoke 0.30 · Thiết lập Windows x64

Aether dùng nhân, trình điều khiển và nền tảng ứng dụng của Windows đang có. Bản này cài Desktop, Bar, Files và bộ giám sát phục hồi cho tài khoản hiện tại. Bộ cài không thay thế nhân Windows, tạo ISO, gỡ thành phần hệ thống hoặc thay đổi dịch vụ bảo mật.

## Chọn cách dùng

**Dùng thử trước** bằng cách giải nén gói Core rồi mở Aether Desktop.cmd. Nhấn **Ctrl+Alt+F10** để trả lại taskbar. Aether Quiet.cmd dùng khói tĩnh. Aether Lite.cmd chỉ mở Bar cùng Explorer. Thoát phiên cũ trước khi đổi chế độ. Hồ sơ Desktop dùng chung giữa bản di động và bản đã cài trong cùng tài khoản.

**Cài trực tiếp** bằng Aether-Smoke-0.30.0-Setup.exe, bản Windows x64 có .NET Framework và WPF. Bộ cài kiểm tra build tối thiểu 19044 và dung lượng ổ đích, hoạt động với tài khoản hiện tại. Đóng mọi phiên Aether trước khi bắt đầu. Đây là bản thử nghiệm chưa ký số. Không cần tắt tính năng bảo vệ Windows để dùng Aether. Nếu máy chặn bộ cài, dừng và kiểm tra nguồn gốc tệp.

1. Chọn **Sương**, **Tĩnh** hoặc **Than**. Hình trong bộ cài được xuất từ renderer với dữ liệu mẫu. Khói trên Desktop chạy bằng shader hoặc tính tĩnh theo chế độ đã chọn.
2. Chọn **Theo màn hình**, **GPU tiết kiệm** hoặc **Khói tĩnh**. GPU tiết kiệm hạ nhịp cập nhật. Chọn khói tĩnh nếu bộ nhớ là ưu tiên chính.
3. Tích các thay đổi muốn dùng trong **Tích hợp với Windows**. Tất cả các thay đổi tùy chọn đều tắt mặc định. Xem lại danh sách rồi bấm **Cài đặt**.
4. Chọn **Mở Desktop** hoặc mở **Aether Smoke** từ Start Menu sau. **Aether Lite** giữ taskbar và Alt+Tab của Windows.

**Cài qua AME Wizard** là đường thử nghiệm dành cho máy ảo hoặc tài khoản thử. Giữ bản Setup.exe cùng phiên bản để hoàn tác. Dùng [AME Wizard](https://amelabs.net/), chọn tệp Aether-Smoke-0.30.0-Playbook.apbx, chọn chế độ chuyển động, rồi hoàn tất cửa sổ Aether Setup. Chỉ dùng một cách cài cho một tài khoản. Playbook không được AME xác minh. Bản này cần phiên Windows có giao diện tương tác. Chưa dùng được để tích hợp vào ISO hoặc chạy cài đặt tự động không người giám sát.

## Nâng cấp từ 0.28.0 hoặc 0.29.0

Với bản đã cài bằng Aether Setup, thoát Desktop và Lite, mở Aether-Smoke-0.30.0-Setup.exe, kiểm tra số phiên bản rồi bấm **Nâng cấp**. Bộ cài yêu cầu tối thiểu 32 MiB trống để thay hai tệp chạy. Hồ sơ, workspace, lối tắt, tùy chọn đăng nhập và các giá trị Windows ban đầu được giữ lại. Bản di động dùng thư mục mới, không chép đè vào thư mục đã cài.

Nếu bị gián đoạn, mở lại bộ cài 0.30.0 và bấm **Kiểm tra và xử lý**. Bản ghi upgrade-v1.json và bản sao .upgrade-prev giúp phục hồi hai tệp cũ trước khi ghi nhận thành công, hoặc dọn bản sao sau khi cài thành công. Đừng xóa các tệp này bằng tay. Nếu tệp trên đĩa đã thay đổi từ bên ngoài, bộ cài sẽ dừng để tránh ghi đè. Để gỡ sau khi đã nâng cấp thành công, dùng bộ cài 0.30.0.

## Đổi bộ icon

Khi Desktop có tiêu điểm, nhấn **F8** để chuyển kiểu. Hoặc nhấp phải lên nền và chọn kiểu dock. Aether lưu lựa chọn riêng cho tài khoản hiện tại, độc lập với ba cảnh Sương, Tĩnh và Than.

| Kiểu | Khi nghỉ | Khi rê chuột |
|---|---|---|
| **Gốc** | Logo từ gói ứng dụng Windows hoặc tệp chạy, đặt trên thanh hẹp bo tròn | Biểu tượng gần con trỏ nâng lên và lớn dần |
| **Khối** | Logo trên nền có màu, gờ sáng và bóng đổ | Cả khối nổi lên, hai ô bên cạnh chuyển động nhẹ |
| **Khói bạc** | Biểu tượng bạc trên nền bán trong suốt | Màu gốc hiện dần theo khoảng cách rồi rút đi khi rời chuột |

Từ trái sang phải có Start, Aether Files, năm ô ứng dụng, Tìm kiếm và Điều khiển. Những ứng dụng đã ghim trong Aether được ưu tiên. Các ô trống dùng Notepad, Calculator, Paint, Terminal và Snipping Tool nếu đã cài, hoặc tiện ích khác có sẵn trên máy. Biểu tượng có thể khác giữa các bản Windows. Bên phải đường phân cách là các cửa sổ đang mở. Vạch sáng chỉ cửa sổ đang hiện, chấm xám chỉ cửa sổ thu nhỏ. Giữ chuột trên ô để đọc tên.

Các công cụ Không gian làm việc, Clipboard, Ảnh chụp, Khay tệp và Tệp trên Desktop vẫn mở được từ menu chuột phải trên nền. Muốn xem nhanh từng kiểu, nhấn **F7** trước rồi dùng **F8**. Nút Aether trên dock vẫn mở Start khi đã thu gọn.

## Thu gọn giao diện

**F7** khi Desktop có tiêu điểm chuyển qua lại giữa bố cục đầy đủ và **Chỉ hiện dock**. Cách khác là nhấp phải lên nền, chọn **Chỉ hiện dock**. Trong chế độ này, nút Start phía trên, nhạc, khay phía trên, đồng hồ và widget đều nhường chỗ cho nền. Các vùng đã ẩn cũng ngừng nhận nhấp chuột. Nhấp phải lên nền để dùng Start, khay hoặc đổi hồ sơ. Aether nhớ trạng thái F7 cho lần mở tiếp theo. Tùy chọn **Dock nhỏ / tiêu chuẩn** vẫn hoạt động độc lập.

Giao diện dùng tỷ lệ hiển thị Windows của màn hình đích, có giới hạn để nằm trong vùng làm việc. Chiều rộng dock phụ thuộc số cửa sổ, kiểu icon và chế độ nhỏ hay tiêu chuẩn. Bấm trên toàn ô biểu tượng. Tắt phóng to khi rê chuột trong menu nhấp phải nếu muốn các biểu tượng giữ nguyên kích thước.

## Điều chỉnh chuyển động

- **Theo màn hình** là chế độ GPU thích ứng. Khi rê chuột, Aether lấy tần số của màn hình chứa cửa sổ. Màn hình 165 Hz có khoảng 6,06 ms mỗi khung. Khi nền không có thao tác, khói giảm về khoảng 18 lần cập nhật mỗi giây và tạm nghỉ khi cửa sổ khác ở trước.
- **GPU tiết kiệm** hướng tới 30 lần cập nhật khói mỗi giây khi tương tác và khoảng 6 khi nghỉ. Tốc độ thực phụ thuộc bội số nguyên của chu kỳ màn hình. Dock vẫn ưu tiên phản hồi ở nhịp màn hình. Aether tự dùng mức tiết kiệm khi Windows báo đang tiết kiệm pin.
- **Khói tĩnh** giữ một trường mật độ dựng sẵn trên CPU. Nếu chuyển từ GPU bằng F6, tiến trình giữ lại thiết bị đồ họa để dùng cho lần bật lại. Muốn khởi động nhẹ nhất, thoát Desktop rồi mở Aether Quiet.cmd hoặc chọn khói tĩnh trước khi khởi chạy. Quiet giữ chế độ tĩnh trong suốt phiên.
- **F6** chuyển lần lượt giữa ba chế độ khi Desktop có tiêu điểm. Menu chuột phải trên nền hiện tần số mà Windows cung cấp và có lựa chọn trực tiếp. Khi Windows tắt hoạt ảnh vùng nội dung, Bar, dock và trường khói bỏ chuyển động nội suy. Thao tác vẫn có hiệu lực.
- Cửa sổ Bar đọc lại tần số khi đổi màn hình. Desktop trong chế độ thay thế vẫn đặt ở màn hình chính. Aether giữ nguyên cấu hình tần số của hệ thống.

## Desktop

| Vùng | Thao tác |
|---|---|
| Aether góc trái trên | Nhấp để mở Start. Gõ tên ứng dụng có hoặc không dấu, dùng mũi tên, Enter hoặc Esc. |
| Cụm nhạc ở giữa | Nhấp tên để yêu cầu đọc phiên media Windows và mở Hôm nay. Dùng ba nút trước, phát hoặc tạm dừng và tiếp theo. Trong Core, kết nối media được trì hoãn đến khi cần. |
| Khay phía phải | Loa, pin, thông báo và nút thoát. Mở khay để kéo âm lượng. Khay Windows trả taskbar chính trong 20 giây nếu Aether đã ẩn nó. |
| Đồng hồ và vòng trạng thái | Nhấp đồng hồ để mở Hôm nay, nhấp vòng bộ nhớ để mở Điều khiển. Vòng bộ nhớ là RAM hệ thống. Nhấp Tập trung để bắt đầu 25 phút, tạm dừng, tiếp tục hoặc xác nhận khi hết giờ. |
| Sương, Tĩnh, Than | Đổi ngay cảnh khói, vị trí đồng hồ, sắc độ và mặc định của dock, widget. Lựa chọn hiệu năng được giữ riêng. Nhấp phải nền để đổi kích thước dock, hiệu ứng phóng to và hiện hoặc ẩn cặp widget. |
| Dock | Chín ô chính và tối đa năm cửa sổ gần đầu danh sách. Rê chuột để xem nhãn. Giữ trên cửa sổ khoảng 330 ms để yêu cầu hình xem trước DWM. Nhấp để kích hoạt, nhấp giữa để thu nhỏ, nhấp phải để xếp cửa sổ. Ctrl+Z hoàn tác bố cục. |
| Chuyển cửa sổ | Alt+Tab, Shift để đảo chiều, Esc để hủy. Ctrl+Alt+K mở thủ công. Có thể giữ Alt+Tab Windows khi cài đặt. |
| Phím tắt Desktop | Ctrl+Alt+Z mở Start, B mở khay, G đưa Desktop lên trước, E mở Files, Space tìm kiếm. Tất cả các phím này dùng cùng Ctrl+Alt và tùy thuộc khả năng đăng ký của Windows. |

## Phạm vi thay đổi và hoàn tác

- Hai tệp chạy được cài vào `%LOCALAPPDATA%\AetherSmoke\Core`. Hai lối tắt vào Start Menu của tài khoản. Khi chọn tự mở, một lối tắt bổ sung vào thư mục Startup cá nhân. Chương trình không ghi đè Winlogon. Desktop chỉ tạm ẩn taskbar chính. Explorer và phím Win vẫn thuộc Windows.
- Có thể chọn riêng nền tối của ứng dụng, nền tối Windows, tắt hiệu ứng trong suốt, hiện đuôi tệp và mở Explorer ở This PC. Các thay đổi này nằm trong HKCU, có thể cần đăng nhập lại và phụ thuộc build Windows.
- Hai tùy chọn chuyển động dùng SystemParametersInfoW, gồm giảm hoạt ảnh vùng nội dung của Windows và kéo khung thay cho toàn bộ cửa sổ. Aether tôn trọng tùy chọn giảm chuyển động của Windows.
- Tùy chọn **Thêm Aether Files vào menu thư mục** tạo mục riêng trong HKCU\Software\Classes\Directory\shell. Trên Windows 11, thử **Hiển thị thêm tùy chọn** ở menu chuột phải. Chỉ hỗ trợ thư mục trên ổ cục bộ cố định. Mục này khởi chạy cửa sổ Files bằng một tiến trình riêng, thoát sau khi đóng bảng. Không đổi ứng dụng mở thư mục mặc định.
- Trước khi ghi, Setup tạo `Core\install-v1.json` chứa giá trị cũ, giá trị dự kiến và mã băm tệp. Hồ sơ Desktop lưu trong `%LOCALAPPDATA%\AetherSmoke\desktop-v1.json`. Không xóa bản ghi khi còn cần hoàn tác.
- **Để gỡ**, chờ tác vụ tệp hoàn tất, nhấn Ctrl+Alt+F10, thoát cả Lite nếu đang chạy và mở lại đúng bản Setup.exe. Chọn **Gỡ và khôi phục**. Nếu lần cài trước bị gián đoạn, dùng cùng thao tác. Bản cài 0.28.0 và 0.29.0 có thể nâng cấp trực tiếp như hướng dẫn trên. Bộ cài giữ các giá trị đã được đổi sau khi cài. Nếu hồ sơ Desktop đã thay đổi, bản cũ trước cài đặt được giữ dưới dạng .bak nếu có. Workspace và tài liệu cá nhân được giữ lại.
- Nếu cả hai tiến trình bị kết thúc cùng lúc khiến taskbar không trở lại, dùng Ctrl+Shift+Esc để mở Task Manager và khởi động lại Windows Explorer. Nếu Explorer đã thoát, mở tác vụ mới explorer.exe. Ctrl+Alt+F10 chỉ kết thúc phiên Desktop. Những tùy chọn cài đặt còn lưu cho tới khi gỡ.

## Kết quả kiểm thử

[So sánh khi nghỉ và khi rê chuột](dock.html) dùng ảnh xuất trực tiếp từ cùng một cảnh mẫu. Trình dựng không đọc lại các ảnh này. Đổi bằng F8 trên Desktop để cảm nhận chuyển động thật.

### Cách dock hoạt động

- Tham khảo [cách Smooth tách biểu tượng ứng dụng và dấu trạng thái](https://github.com/fursonek/smooth/blob/f8599a83c7216d11eca02cb884f4af203839281f/crates/shell/src/views/bar.rs) và [cách nạp icon](https://github.com/fursonek/smooth/blob/f8599a83c7216d11eca02cb884f4af203839281f/crates/shell/src/icons.rs). Aether có [mã vẽ riêng](../src/dock_art.rs). Logo lấy từ gói đã đăng ký với tài khoản qua [GetPackagesByPackageFamily](https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getpackagesbypackagefamily), tài nguyên EXE hoặc icon do cửa sổ cung cấp.
- Trên GPU, [DirectComposition](../src/desktop_gpu.rs) giữ riêng biểu tượng, quầng sáng và lớp màu cho kiểu bạc. Khi con trỏ di chuyển, Aether đổi độ lớn, tọa độ và độ đậm. Nền khói 3D vẫn được shader tính theo thời gian và vị trí con trỏ. Quầng dưới icon dùng chung một mặt nạ tính từ sáu lát mật độ, chưa mô phỏng một thể tích riêng cho mỗi ô.
- [Vùng bấm](../src/surface.rs) giữ thứ tự trái phải và mở lên theo độ nâng của biểu tượng. Thanh chỉ báo cửa sổ nằm yên. Vùng trống giữa nhóm công cụ và cửa sổ tách hai nhóm. Tên ô hiện khi rê chuột. Khi Windows bật giảm chuyển động, Aether bỏ chuyển tiếp phóng to.
- [Kiểm tra cửa sổ và phím tắt](../results/os30/minimal/run.txt) đã thử chín lần đổi kiểu, giữ phím, mở lại Start ở đúng tọa độ và ẩn thanh trên. [Kiểm tra nhận diện](../results/os30/targets.txt) đối chiếu ID trong Start, manifest và tài nguyên ảnh cho năm ứng dụng trên máy thử. Chưa khởi chạy cả năm ứng dụng thật trên phiên làm việc cá nhân.

### Nhịp cập nhật

Máy thử dùng màn hình chính 1920 × 1200 ở 125%. [Đồng hồ đầu ra của Windows](../results/os30/clock.txt) cho chu kỳ 6,0606 ms, tương ứng 165 Hz. Thử nghiệm chạy trên desktop Win32 cách ly, dùng thông điệp di chuột và rời chuột tổng hợp. Các mốc dưới đây đo sau [IDCompositionDevice::Commit](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-commit). Đây là nhịp gửi cập nhật. Dữ liệu DWM gộp mọi cửa sổ và không xác nhận số khung riêng của Aether thật sự được quét ra màn hình.

| Kiểu trên Intel UHD | Độ dài quét chuột | Cập nhật icon mỗi giây | P95 giữa hai lần cập nhật icon | CPU Shell + Bar trên toàn máy | Vùng dock khi có ba cửa sổ |
|---|---:|---:|---:|---:|---:|
| [Gốc](../results/os30/recovery/run.txt) | 30 s | 165,00 | 6,43 ms | 0,417% | 660 × 55 px |
| [Khối](../results/os30/volume/run.txt) | 3 s | 165,06 | 6,41 ms | 0,495% | 735 × 64 px |
| [Khói bạc](../results/os30/silver/run.txt) | 3 s | 165,04 | 6,39 ms | 0,573% | 660 × 55 px |

Các lượt ngắn đủ phát hiện lỗi rõ rệt, chưa đủ xếp hạng ba kiểu. [Đo diện tích](../results/os30/display.txt) so với cùng nền khi ẩn dock, bỏ bóng mờ ngoài viền. Ở 1280 × 720, kiểu Gốc và Khói bạc chiếm 2,52%, Khối 3,19%. [Đo riêng NVIDIA](../results/os30/nvidia/run.txt) và [chuyển chế độ](../results/os30/cycles/run.txt) chạy trên cùng máy. [Sai lệch shader](../results/os30/diagnostics.txt) được đo với bộ tính đầy đủ của cùng phiên bản.

Trong [bài đo riêng Bar 90 giây](../results/os30/bar-soak/run.txt), 14.848 khung được gửi trong 90,002 giây, trung bình 164,97 lần/giây. Độ trễ p95 từ sự kiện tổng hợp tới khi gửi khung là 9,406 ms trên 960 sự kiện. [Đối chiếu mốc cuối mỗi khung](../results/os30/timing.csv) cho p95 là 6,671 ms, 16 trong 14.847 khoảng vượt 1,5 chu kỳ, dài nhất 11,086 ms. Trường interval_ms trong log gốc là khoảng giữa hai lần **bắt đầu** vẽ. Bar riêng đạt đỉnh 40,95 MiB.

Trong Eco trên màn hình này, khói nhận 27,5 lần cập nhật/giây và mặt phẳng icon 165,05 lần/giây. Các tốc độ khác mới được kiểm tra bằng mô phỏng thời gian.

### Tải Intel UHD

Bộ đếm GPU Engine của Windows lấy 14 mẫu trong mỗi đoạn 7 giây. Mỗi ô là trung vị tải của engine bận nhất thuộc tiến trình Bar. Con số này không phải tổng tải của cả GPU và không bao gồm tiến trình DWM.

| Bản và chế độ | Nghỉ | Rê trên khói | Rê qua dock | CPU toàn máy khi rê qua dock |
|---|---:|---:|---:|---:|
| [0.29 theo màn hình](../results/os30/gpu-029/run.txt) | 17,15% | 76,62% | 72,18% | 1,171% |
| [0.30 theo màn hình](../results/os30/gpu/run.txt) | 9,55% | 77,50% | 60,96% | 0,513% |
| [0.30 tiết kiệm](../results/os30/gpu-eco/run.txt) | 5,64% | 26,76% | 28,62% | 0,323% |

Tải khi rê trực tiếp trên khói chưa giảm. Hai phiên bản nhận cùng đường rê tổng hợp. Chỉ 0.30 có bộ đếm riêng cho icon và chế độ phát lại bỏ qua sự kiện rời chuột ngoài ý muốn trên desktop cách ly. Không thể xác nhận 0.29 đã hiển thị đủ các trạng thái nâng icon ở lượt đối chiếu. Vì vậy không suy ra mức tăng tốc của riêng bộ vẽ icon từ bảng này.

### Bộ nhớ và phục hồi

- Mục tiêu tổng bộ nhớ thường trú 30–50 MiB **chưa đạt khi dùng GPU**. Cộng working set của hai tiến trình, bao gồm các trang dùng chung ở mỗi tiến trình. Trên Intel, lúc khởi động đo 59,59 MiB, trong bài rê qua dock lên 64,01 MiB, khi mở nhiều bảng lên 86,41 MiB. Đỉnh phần riêng USS là 40,18 MiB. Không ép Windows thu hồi working set.
- [Khởi động tĩnh](../results/os30/static/run.txt) đo 30,65 MiB, khi mở Start 36,36 MiB, đỉnh 57,90 MiB trong cùng chuỗi bảng. [GPU tiết kiệm](../results/os30/eco/run.txt) giảm nhịp khói và vẫn cấp nhịp riêng cho dock. Lượt này có đỉnh 94,92 MiB.
- [Phân tích theo mô-đun](../results/os30/resident/resident.csv) dùng [QueryWorkingSet](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-queryworkingset), [cờ trang](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-psapi_working_set_block) và [tên tệp ánh xạ](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-getmappedfilenamew) trên hai tiến trình thử. Ở lần mở Search đầu, nhóm trang không gắn tên tệp tăng 13,68 MiB. Không thể quy tất cả các trang này cho một thư viện. Bản thử dùng chung thiết bị GPU cho chữ đạt đỉnh [98,02 MiB](../results/os30/trial/shared-cold/run.txt) và [88,11 MiB](../results/os30/trial/shared-warm/run.txt), nên đã được loại khỏi bản phát hành.
- Bài thử phục hồi trả lại thanh tác vụ giả sau thoát thường, lỗi tiến trình, mất tiến trình giám sát và treo. Lần treo mất 9,03 giây. Cần xác minh thêm trên máy khác và khi cài thật. Chưa có thử nghiệm sử dụng liên tục tám giờ.

[Bài mở lại Desktop 20 lần](../results/os30/reopen/run.txt) kiểm tra Files, tìm kiếm và kích hoạt lại cửa sổ đã thu nhỏ. [Shell](../results/os30/shell/run.txt), [Lite](../results/os30/lite/run.txt) và [UI Automation](../results/os30/access.txt) có nhật ký riêng. [Tổng hợp các ngưỡng](../results/os30/check.txt) tách đánh giá nhịp khung khỏi [điều kiện bộ nhớ](../results/os30/check-memory.txt).

[Bộ cài](../results/os30/setup-test.txt) đã kiểm tra mô phỏng nâng cấp từ 0.28.0. [Hai bộ cài 0.29.0 và 0.30.0](../results/os30/upgrade-test.txt) đã chạy thử thay tệp, hoàn tác khi bị ngắt, giữ hồ sơ và gỡ trong thư mục tạm. [Mã băm](../results/os30/packages.json) dùng để kiểm tra tệp phát hành. Bản Core giữ đúng hai tệp chạy đã đo.

### Tái lập

- Biên dịch `cargo build --release --locked` và đặt `aether-lab.exe`, `aether-shell.exe` vào `out/shell` với tên `Aether Bar.exe`, `Aether Shell.exe` như trong Core. Dùng môi trường Python có Pillow và psutil.
- `python tools/check-display.py` xuất ảnh, đo phạm vi và so sánh bố cục của ba kiểu ở hai độ phân giải. `python tools/isolated-multi.py --replace-test --cadence-only --test-dock-only` kiểm tra các phím F7 và F8.
- `python tools/isolated-multi.py --replace-test --stress` chạy bài 30 giây cho mỗi vùng. Hai lệnh có đuôi `--replace-test --cadence-only --finish-1` và `--replace-test --cadence-only --finish-2` ghi vào thư mục volume và silver. Mỗi bài dùng thư mục hồ sơ tạm và luồng chuột tổng hợp có sự kiện rời riêng.
- Để kiểm đủ nhịp, chạy tiếp cùng công cụ lần lượt với `--replace-test --vapor-nvidia`, `--replace-test --eco-profile`, `--replace-test --static-desktop`, `--replace-test --cycle-test` và `--frame-test --stress`. Lượt NVIDIA yêu cầu máy có GPU tương ứng.
- `python tools/verify-pacing.py` kiểm tra nhịp gửi, độ trễ và kịch bản phục hồi. Thêm `--require-memory` để kiểm luôn ngưỡng 50 MiB. Phiên bản này vẫn trượt ngưỡng đó.
