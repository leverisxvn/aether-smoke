# Aether Smoke 0.29 · Thiết lập Windows x64

Aether dùng nhân, trình điều khiển và nền tảng ứng dụng của Windows đang có. Bản này cài Desktop, Bar, Files và bộ giám sát phục hồi cho tài khoản hiện tại. Bộ cài không thay thế nhân Windows, tạo ISO, gỡ thành phần hệ thống hoặc thay đổi dịch vụ bảo mật.

## Chọn cách dùng

**Dùng thử trước** bằng cách giải nén gói Core rồi mở Aether Desktop.cmd. Nhấn **Ctrl+Alt+F10** để trả lại taskbar. Aether Quiet.cmd dùng khói tĩnh. Aether Lite.cmd chỉ mở Bar cùng Explorer. Thoát phiên cũ trước khi đổi chế độ. Hồ sơ Desktop dùng chung giữa bản di động và bản đã cài trong cùng tài khoản.

**Cài trực tiếp** bằng Aether-Smoke-0.29.0-Setup.exe, bản Windows x64 có .NET Framework và WPF. Bộ cài kiểm tra build tối thiểu 19044 và dung lượng ổ đích, hoạt động với tài khoản hiện tại. Đóng mọi phiên Aether trước khi bắt đầu. Đây là bản thử nghiệm chưa ký số. Không cần tắt tính năng bảo vệ Windows để dùng Aether. Nếu máy chặn bộ cài, dừng và kiểm tra nguồn gốc tệp.

1. Chọn **Sương**, **Tĩnh** hoặc **Than**. Hình trong bộ cài được xuất từ renderer với dữ liệu mẫu. Khói trên Desktop chạy bằng shader hoặc tính tĩnh theo chế độ đã chọn.
2. Chọn **Theo màn hình**, **GPU tiết kiệm** hoặc **Khói tĩnh**. GPU tiết kiệm hạ nhịp cập nhật. Chọn khói tĩnh nếu bộ nhớ là ưu tiên chính.
3. Tích các thay đổi muốn dùng trong **Tích hợp với Windows**. Tất cả các thay đổi tùy chọn đều tắt mặc định. Xem lại danh sách rồi bấm **Cài đặt**.
4. Chọn **Mở Desktop** hoặc mở **Aether Smoke** từ Start Menu sau. **Aether Lite** giữ taskbar và Alt+Tab của Windows.

**Cài qua AME Wizard** là đường thử nghiệm dành cho máy ảo hoặc tài khoản thử. Giữ bản Setup.exe cùng phiên bản để hoàn tác. Dùng [AME Wizard](https://amelabs.net/), chọn tệp Aether-Smoke-0.29.0-Playbook.apbx, chọn chế độ chuyển động, rồi hoàn tất cửa sổ Aether Setup. Chỉ dùng một cách cài cho một tài khoản. Playbook không được AME xác minh. Bản này cần phiên Windows có giao diện tương tác. Chưa dùng được để tích hợp vào ISO hoặc chạy cài đặt tự động không người giám sát.

## Nâng cấp từ 0.28.0

Với bản đã cài bằng Aether Setup, thoát Desktop và Lite, mở Aether-Smoke-0.29.0-Setup.exe, kiểm tra số phiên bản rồi bấm **Nâng cấp**. Bộ cài yêu cầu tối thiểu 32 MiB trống để thay hai tệp chạy. Hồ sơ, workspace, lối tắt, tùy chọn đăng nhập và các giá trị Windows ban đầu được giữ lại. Bản di động dùng thư mục mới, không chép đè vào thư mục đã cài.

Nếu bị gián đoạn, mở lại bộ cài 0.29.0 và bấm **Kiểm tra và xử lý**. Bản ghi upgrade-v1.json và bản sao .upgrade-prev giúp phục hồi hai tệp cũ trước khi ghi nhận thành công, hoặc dọn bản sao sau khi cài thành công. Đừng xóa các tệp này bằng tay. Nếu tệp trên đĩa đã thay đổi từ bên ngoài, bộ cài sẽ dừng để tránh ghi đè. Để gỡ sau khi đã nâng cấp thành công, dùng bộ cài 0.29.0.

## Thu gọn giao diện

**F7** khi Desktop có tiêu điểm chuyển qua lại giữa bố cục đầy đủ và **Chỉ hiện dock**. Cách khác là nhấp phải lên nền, chọn **Chỉ hiện dock**. Trong chế độ này, Start, nhạc, khay phía trên, đồng hồ và widget đều nhường chỗ cho nền. Các vùng đã ẩn cũng ngừng nhận nhấp chuột. Nhấp phải lên nền để dùng Start, khay hoặc đổi hồ sơ. Aether nhớ trạng thái F7 cho lần mở tiếp theo. Tùy chọn **Dock nhỏ / tiêu chuẩn** vẫn hoạt động độc lập.

Giao diện dùng tỷ lệ hiển thị Windows của màn hình đích, có giới hạn để nằm trong vùng làm việc. Trên màn hình 1920 × 1200 ở 125%, dock tiêu chuẩn có ba ứng dụng rộng khoảng 735 px, cao khoảng 64 px kể cả viền. Bấm trên toàn ô biểu tượng. Tắt phóng to khi rê chuột trong menu nhấp phải nếu muốn các biểu tượng giữ nguyên kích thước.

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
| Dock | Chín thao tác nhanh và tối đa năm cửa sổ gần đầu danh sách. Rê chuột để xem nhãn. Giữ trên cửa sổ khoảng 330 ms để yêu cầu hình xem trước DWM. Nhấp để kích hoạt, nhấp giữa để thu nhỏ, nhấp phải để xếp cửa sổ. Ctrl+Z hoàn tác bố cục. |
| Chuyển cửa sổ | Alt+Tab, Shift để đảo chiều, Esc để hủy. Ctrl+Alt+K mở thủ công. Có thể giữ Alt+Tab Windows khi cài đặt. |
| Phím tắt Desktop | Ctrl+Alt+Z mở Start, B mở khay, G đưa Desktop lên trước, E mở Files, Space tìm kiếm. Tất cả các phím này dùng cùng Ctrl+Alt và tùy thuộc khả năng đăng ký của Windows. |

## Phạm vi thay đổi và hoàn tác

- Hai tệp chạy được cài vào `%LOCALAPPDATA%\AetherSmoke\Core`. Hai lối tắt vào Start Menu của tài khoản. Khi chọn tự mở, một lối tắt bổ sung vào thư mục Startup cá nhân. Chương trình không ghi đè Winlogon. Desktop chỉ tạm ẩn taskbar chính. Explorer và phím Win vẫn thuộc Windows.
- Có thể chọn riêng nền tối của ứng dụng, nền tối Windows, tắt hiệu ứng trong suốt, hiện đuôi tệp và mở Explorer ở This PC. Các thay đổi này nằm trong HKCU, có thể cần đăng nhập lại và phụ thuộc build Windows.
- Hai tùy chọn chuyển động dùng SystemParametersInfoW, gồm giảm hoạt ảnh vùng nội dung của Windows và kéo khung thay cho toàn bộ cửa sổ. Aether tôn trọng tùy chọn giảm chuyển động của Windows.
- Tùy chọn **Thêm Aether Files vào menu thư mục** tạo mục riêng trong HKCU\Software\Classes\Directory\shell. Trên Windows 11, thử **Hiển thị thêm tùy chọn** ở menu chuột phải. Chỉ hỗ trợ thư mục trên ổ cục bộ cố định. Mục này khởi chạy cửa sổ Files bằng một tiến trình riêng, thoát sau khi đóng bảng. Không đổi ứng dụng mở thư mục mặc định.
- Trước khi ghi, Setup tạo `Core\install-v1.json` chứa giá trị cũ, giá trị dự kiến và mã băm tệp. Hồ sơ Desktop lưu trong `%LOCALAPPDATA%\AetherSmoke\desktop-v1.json`. Không xóa bản ghi khi còn cần hoàn tác.
- **Để gỡ**, chờ tác vụ tệp hoàn tất, nhấn Ctrl+Alt+F10, thoát cả Lite nếu đang chạy và mở lại đúng bản Setup.exe. Chọn **Gỡ và khôi phục**. Nếu lần cài trước bị gián đoạn, dùng cùng thao tác. Bản cài 0.28.0 có thể nâng cấp trực tiếp như hướng dẫn trên. Bộ cài giữ các giá trị đã được đổi sau khi cài. Nếu hồ sơ Desktop đã thay đổi, bản cũ trước cài đặt được giữ dưới dạng .bak nếu có. Workspace và tài liệu cá nhân được giữ lại.
- Nếu cả hai tiến trình bị kết thúc cùng lúc khiến taskbar không trở lại, dùng Ctrl+Shift+Esc để mở Task Manager và khởi động lại Windows Explorer. Nếu Explorer đã thoát, mở tác vụ mới explorer.exe. Ctrl+Alt+F10 chỉ kết thúc phiên Desktop. Những tùy chọn cài đặt còn lưu cho tới khi gỡ.

## Kết quả và phạm vi xác minh

### Kích thước và hiển thị

[So sánh có thanh kéo](compare-display.html) · [Desktop 1920 × 1200 ở 125%](../results/os29/native.png) · [Chỉ hiện dock](../results/os29/dock-only.png) · [Start](../results/os29/start.png) · [Khay hệ thống](../results/os29/tray.png)

So sánh cùng cảnh Sương với ba ứng dụng ở 1280 × 720, [lần dựng trước](../results/os29/prior/suong.png) và [lần dựng mới](../results/os29/suong.png). Hình chữ nhật bao phần nền dock thu từ 796 × 74 px xuống 588 × 51 px, giảm xấp xỉ 49% diện tích. Phép đo tính cả viền ngoài và bỏ qua nhãn nổi khi rê chuột. Nút vẫn nhận nhấp chuột trên diện tích 46 × 44 đơn vị ở chế độ tiêu chuẩn. Các cụm phía trên cao 36 đơn vị. Đồng hồ, hai vòng đo và bộ chọn hồ sơ dùng chung một trục. Chiều cao cửa sổ Start và chiều rộng Bar được thu gọn theo DPI.

Chữ và hình của Desktop, Start, khay và bảng chuyển cửa sổ được dựng với hai mẫu mỗi trục rồi gộp bốn mẫu màu có alpha nhân trước. Chỉ phần giao diện cần đổi được cập nhật trong DirectComposition. Icon ứng dụng dùng nội suy bậc ba qua WIC, dự phòng bằng DrawIconEx khi không đọc được nguồn. Icon gốc ít chi tiết có thể vẫn mềm ở DPI cao. Chữ trong Bar dùng DirectWrite ở độ phân giải vật lý. Ảnh trong bộ cài là khung mẫu xuất bằng ứng dụng, phục vụ lựa chọn hồ sơ.

### Thiết kế và giới hạn phép đo

Bản 0.28 chia đôi nhịp Bar trên màn 165 Hz và dùng WM_TIMER cho Desktop. [Nhịp hiển thị](../src/cadence.rs) đọc tử số và mẫu số của đường hiển thị đang hoạt động, dùng EnumDisplaySettingsW khi thiếu dữ liệu và chọn 60 Hz nếu cả hai nguồn đều không dùng được. Đồng hồ chờ độ phân giải cao nhận cả thông điệp cửa sổ. Bộ lập lịch bỏ qua khung quá hạn thay vì vẽ dồn. Khói, chuyển hồ sơ và vị trí con trỏ chạy theo thời gian thực. Hệ giảm chấn giữ vận tốc khi đảo hướng. Trường mật độ lấy mẫu nội suy ba chiều trên lưới số 64³, chiếu qua 20 lớp và tính tự che sáng. Khi con trỏ di chuyển trên màn hình tần số cao, vùng tương tác được tính mỗi khung. Vùng xa lưu hai mẫu độ sáng 16 bit mỗi tia để nội suy theo thời gian. Trên màn 165 Hz, mỗi nhóm điểm ở xa tính mốc mới sau bốn chu kỳ. Lịch sử bị loại khi con trỏ đi qua, khi thay đổi chế độ hoặc khi chuyển cảnh. Bộ nhớ tạm của dock có giới hạn 33 mức. DirectComposition chỉ cập nhật phần biểu tượng và nhãn bị thay đổi.

Máy thử chạy Windows, 1920 × 1200 ở 165 Hz, DPI 125%. [Đồng hồ đích](../results/os29/clock.txt) ghi trung vị 60.606 tick trên bộ đếm 10 MHz, tương ứng 165 Hz. Thống kê toàn DWM thay đổi theo nội dung hiển thị, không gán được từng lần trình bày cho Aether. [Tài liệu Microsoft về đồng hồ compositor](https://learn.microsoft.com/en-us/windows/win32/directcomp/compositor-clock/compositor-clock) mô tả phạm vi phép đo này.

Các lần chạy tự động mở cửa sổ trên một Win32 desktop tách biệt, dùng thanh tác vụ thử và gửi sự kiện bằng PostMessage. Nhịp Desktop bên dưới lấy dấu thời gian sau Commit. Nhịp Bar lấy hiệu hai mốc sau khi gửi hình qua layered window. Thời gian đầu vòng vẽ và chi phí dựng hình được báo riêng. Các số này không chứng minh FPS quét ra tấm nền, độ trễ vật lý của chuột hay trải nghiệm game. Kiểm thử thời gian cho nhiều tần số bằng số học không thay thế chạy trên phần cứng tương ứng.

### Kết quả thực nghiệm

[Xem dữ liệu tổng hợp](../results/os29/timing.csv). Mỗi cử chỉ Intel dài 30 giây, NVIDIA và Eco dài 3 giây. Số khoảng thời gian thiếu mẫu là 0. Các cột thời gian tính bằng ms. Cột cuối đếm các khoảng trên 1,5 chu kỳ. Nhịp được tính từ lần gửi đầu tới lần cuối. Cả hai hàng Eco đều đo lúc gửi khung khói. Hàng dock mô tả chuyển động của con trỏ qua dock, không đo riêng tần số vẽ lớp biểu tượng. Các số này có thể thay đổi theo tải máy.

| Thử nghiệm | Mục tiêu | Lần gửi/giây | Trung vị | p95 | p99 | Dài nhất | Khoảng chậm |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Intel UHD, nền](../results/os29/recovery/smoke.csv) | 165 | 164,98 | 6,09 | 6,42 | 6,58 | 9,66 | 1 |
| [Intel UHD, dock](../results/os29/recovery/dock.csv) | 165 | 165,00 | 6,09 | 6,51 | 6,79 | 8,74 | 0 |
| [RTX 4060, nền](../results/os29/nvidia/smoke.csv) | 165 | 164,99 | 6,11 | 6,48 | 6,65 | 6,88 | 0 |
| [RTX 4060, dock](../results/os29/nvidia/dock.csv) | 165 | 165,00 | 6,09 | 6,55 | 6,99 | 7,42 | 0 |
| [Eco Intel, nền](../results/os29/eco/smoke.csv) | 27,5 | 27,50 | 36,39 | 36,97 | 37,25 | 37,25 | 0 |
| [Eco Intel, dock](../results/os29/eco/dock.csv) | 27,5 | 27,50 | 36,38 | 36,92 | 37,88 | 37,88 | 0 |
| [Bar Compact, 90 giây](../results/os29/bar-soak/bar.csv.frames.csv) | 165 | 164,96 | 6,06 | 6,78 | 7,79 | 10,51 | 19 |

[Bar Compact](../results/os29/bar-soak/run.txt) dùng cửa sổ thật và dữ liệu tổng hợp, tắt lấy mẫu nền thật. Nếu tính cả thời gian trước lần gửi đầu, Bar gửi 164,94 khung mỗi giây. P95 dựng hình là 4,59 ms. Trong 960 phản hồi có dấu thời gian, p95 từ gửi thông điệp đến hoàn thành vẽ là 9,69 ms.

Ở bản thử đầu tiên của shader nội suy, [một lần gửi cách lần trước hơn 310 ms](../results/os29/first-stress/run.txt). Sau khi gộp các nhánh tích phân vào một vòng lặp chung, bytecode giảm từ 36.676 xuống 15.308 byte. Khoảng cách lớn nhất trên nền Intel trong lần đo mới là 9,66 ms. Một lần [đo trung gian](../results/os29/round-two/run.txt) ghi 7,64 ms. Chưa đủ dữ liệu để kết luận nguyên nhân duy nhất hoặc đảm bảo hết khựng trên mọi trình điều khiển. So sánh 64 khung GPU với kết quả tính toàn bộ tia mỗi lần, sai lệch tuyệt đối trung bình 0,01652 trên 255 mỗi kênh. Bài thử dùng bước thời gian cố định với ba hồ sơ.

**Tải GPU** dùng PDH, lấy trung vị của 14 lần đọc cách nhau 0,5 giây cho mỗi giai đoạn. Mỗi lần lấy engine bận nhất của tiến trình Bar. Đây là mức bận ở nhịp hoạt động của GPU lúc đo, không quy đổi trực tiếp sang điện năng. Cử chỉ trên 0.28 được điều chỉnh theo vị trí dock cũ. Hai phiên bản gửi số khung khác nhau.

| Phiên | Nghỉ | Nền | Dock |
|---|---:|---:|---:|
| [Core Intel](../results/os29/gpu/run.txt) | 17,20 % | 77,64 % | 73,04 % |
| [Eco Intel](../results/os29/gpu-eco/run.txt) | 5,65 % | 26,70 % | 31,34 % |
| [0.28 Intel](../results/os29/gpu-028/run.txt) | 41,28 % | 77,14 % | 73,83 % |

**Bộ nhớ** cộng working set (WS) hai tiến trình Shell và Bar. Chỉ số này có thể tính trùng trang chia sẻ. USS cộng các trang riêng đang cư trú. Các giá trị đỉnh là mẫu cao nhất, không bao gồm DWM, bộ nhớ GPU, bộ cài hoặc Files chạy độc lập. Không ép Windows thu nhỏ working set.

| Chế độ | WS sau mở | Đỉnh WS khi thử cả phiên | Đỉnh USS |
|---|---:|---:|---:|
| [Intel UHD](../results/os29/recovery/run.txt) | 57,01 | 83,65 | 38,65 |
| [RTX 4060](../results/os29/nvidia/run.txt) | 55,85 | 82,06 | 29,23 |
| [Eco Intel](../results/os29/eco/run.txt) | 56,94 | 82,15 | 37,96 |
| [Khói tĩnh](../results/os29/static/run.txt) | 28,18 | 55,35 | 17,72 |

Đơn vị MiB. Mục tiêu 30–50 MiB tổng WS chưa đạt. Trong lần chạy Intel, tổng WS đo tới cuối thao tác rê dock là 62,25 MiB trước khi mở các bảng khác. Bar Compact đo riêng đạt đỉnh 41,43 MiB. CPU trung bình của hai tiến trình tính theo toàn máy trong hai cử chỉ Intel là 0,250% trên nền và 1,195% khi rê qua dock. Mẫu nghỉ ba giây cuối chuỗi đạt 0,104%.

Lỗi tạo thiết bị lặp lại từng làm WS tăng tới [225,85 MiB](../results/os29/initial-cycles.txt). Sau khi sửa, [vòng thứ 10](../results/os29/cycles/run.txt) còn 63,25 MiB và số handle của Bar thay đổi từ 342 ở vòng 2 đến 342 ở vòng cuối. [Mở lại Desktop trong Lite 20 lần](../results/os29/reopen/run.txt) ghi USS lần đầu 38,97 MiB và lần cuối 42,91 MiB. Đây là phép thử ngắn.

**Phục hồi và cập nhật** trên desktop thử mất 0,06 giây khi thoát, 0,04 giây khi Bar dừng, 1,08 giây khi tiến trình chủ dừng và 9,06 giây khi Bar treo. [Kiểm tra bộ cài](../results/os29/setup-test.txt) dùng thư mục và registry thử, mô phỏng hai thao tác SPI. [Thử nâng cấp chéo](../results/os29/upgrade-test.txt) chạy logic hai bộ cài 0.28 và 0.29 với tệp thật trong thư mục tạm, ngắt sau từng bước thay tệp, hoàn tác rồi nâng cấp và gỡ. Bài thử chéo chỉ chạy khi còn bản Setup 0.28 đúng mã băm gốc trước dọn gói.

[Core](../results/os29/Core.txt) qua 97 bài, [Sessions](../results/os29/Sessions.txt) qua 100 bài. Mỗi cấu hình mặc định bỏ qua 13 bài. Đã chạy riêng [bốn kiểm thử bổ sung](../results/os29/diagnostics.txt) trên Core gồm phạm vi desktop, tìm kiếm tổng hợp và đối chiếu khói trên Bar và Desktop. Đã kiểm tra [kích thước, màu cạnh, Start, khay](../results/os29/display.txt) và [F7](../results/os29/minimal/run.txt). Chưa xác nhận phiên đăng nhập thật, mọi build Windows, cài AME trên máy ảo, ISO, thao tác trực tiếp trong 8 giờ, màn phối hợp nhiều tần số hoặc màn 120/144 Hz vật lý.

### Cách thử lại trên Windows x64

Chuẩn bị Rust MSVC, Windows SDK, Python với psutil, Pillow và PyYAML, 7-Zip, PowerShell 7 và .NET Framework 4.x với WPF. Chạy từ gốc dự án. Không dùng đồng thời nhiều bài thử Win32 vì chúng dùng cùng tên mutex. Thoát các phiên Aether đang dùng trước khi thử. Các kiểm thử Core dùng tệp trong out/shell. Đóng gói sẽ dọn bộ nhớ đệm biên dịch ở cuối quy trình.

```powershell
cargo test --release --locked
cargo test --release --locked --features sessions
cargo clippy --release --locked --all-targets -- -D warnings
cargo clippy --release --locked --all-targets --features sessions -- -D warnings
cargo build --release --locked
New-Item -ItemType Directory -Force out/shell
Copy-Item target/release/aether-lab.exe 'out/shell/Aether Bar.exe'
Copy-Item target/release/aether-shell.exe 'out/shell/Aether Shell.exe'
python -X utf8 tools/display-clock.py
python -X utf8 tools/isolated-multi.py --replace-test --stress
python -X utf8 tools/isolated-multi.py --replace-test --cadence-only --test-dock-only
python -X utf8 tools/isolated-multi.py --replace-test --cycle-test
python -X utf8 tools/isolated-multi.py --replace-test --static-desktop
python -X utf8 tools/isolated-multi.py --replace-test --eco-profile
python -X utf8 tools/isolated-multi.py --replace-test --vapor-nvidia
python -X utf8 tools/isolated-multi.py --frame-test --stress
python -X utf8 tools/isolated-multi.py --shell-test --tray --stress
python -X utf8 tools/isolated-multi.py --shell-test
python -X utf8 tools/isolated-multi.py --shell-test --tray
python -X utf8 tools/isolated-multi.py --replace-test --gpu-test
python -X utf8 tools/isolated-multi.py --replace-test --gpu-test --eco-profile
python -X utf8 tools/access-test.py
python -X utf8 tools/verify-pacing.py
python -X utf8 tools/verify-pacing.py --require-memory
cargo test --release --locked --bin aether-lab staggered_radiance -- --ignored --nocapture
python -X utf8 tools/check-display.py
python -X utf8 tools/test-release.py
python -X utf8 tools/package.py
```
