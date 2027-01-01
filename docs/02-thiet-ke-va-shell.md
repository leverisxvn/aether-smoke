# Aether Smoke · Từ vật liệu đến thao tác

> Bản nghiên cứu 0.1. Xem [các thay đổi cho 0.2](06-khoi-va-thanh-aether.md) để đối chiếu mô phỏng và thanh ngữ cảnh mới.

## Tầm nhìn và ba hướng sáng tạo

Mục tiêu đầu tiên là giảm thời gian rời công việc để tìm lệnh rồi trở lại đúng vị trí cũ. Người dùng cần nhìn thấy nguồn, các đích và đường hủy trước khi buông chuột. Trong cửa sổ Lab, vật liệu chiếm nhiều diện tích để kiểm tra. Khi sang Shell, chỉ vùng đang tương tác mới cần thay đổi theo thời gian.

| Hướng | Quy tắc | Thế mạnh | Rủi ro và phép thử |
|---|---|---|---|
| **Hợp lưu** | Một nguồn tách thành ít đích có nhãn cố định, thu về nguồn khi hủy. | Cho phép hành động trực tiếp và đảo chiều. | Kiểm tra nhả nhầm khi đổi hướng nhanh, so thời gian thao tác với menu thường. |
| Lớp mật độ | Vị trí mọi mục giữ nguyên. Mức ưu tiên điều khiển độ đậm của dấu hiệu cạnh nhãn và lượng chi tiết. | Đọc lướt tốt trong trạng thái tĩnh, thích hợp tìm kiếm. | Nếu quá nhiều mức dễ gây nhiễu. Thử ba mức khi tắt màu và đo tỷ lệ tìm đúng. |
| Dòng công việc | Quan hệ trước và sau tổ chức đường trở về giữa cửa sổ, tệp và workspace. | Có thể giảm thời gian khôi phục công việc sau gián đoạn. | Trật tự tự đổi có thể phá trí nhớ không gian. Đo thời gian tìm lại sau 5 phút và số lần chọn nhầm. |

Chọn **Hợp lưu** để thử đầu tiên vì có thể kiểm chứng sự liên tục và khả năng hủy bằng một cử chỉ ngắn. Hai hướng sau cần tập dữ liệu truy vấn và phiên làm việc thật. Trong bản thử, giữ chuột rồi kéo sang các nhánh để đổi mẫu hoặc phát lại. Đích hoạt động ngay khi xuất hiện. Nhả ở khoảng trống hoặc Esc để hủy. Nguồn là trường vật liệu, không phải một ứng dụng hệ thống.

## Nguyên tắc vật liệu

[Hấp thụ và tán xạ](https://www.pbr-book.org/4ed/Volume_Scattering/Volume_Scattering_Processes) mô tả sự giảm và chuyển hướng ánh sáng, [độ truyền qua](https://www.pbr-book.org/4ed/Volume_Scattering/Transmittance) phụ thuộc đoạn môi trường ánh sáng đi qua. Lab mượn quy luật bão hòa cho màu hiển thị. Đây là trường thủ tục 2D gồm bảy lớp nhiễu biến dạng, biên, lõi, sương mỏng và đáp ứng hàm mũ. Chưa giải phương trình chất lưu, truyền bức xạ 3D hay bảo toàn khối lượng. Hệ số là biến thiết kế theo cảm nhận.

| Thuộc tính | Hành vi mong muốn của Shell | Hiện trạng Lab |
|---|---|---|
| Mật độ, chiều sâu | Đánh dấu chủ thể, giữ độ tương phản chữ độc lập. | Mật độ điều chỉnh năng lượng lớp. DirectWrite ở lớp trên. |
| Hội tụ và hợp nhất | Gom lựa chọn cùng nguồn, giữ dấu vết hành động cho tới khi commit. | Lò xo đưa các nhánh về cùng một trường, chưa gom dữ liệu thật. |
| Khuếch tán và tan biến | Thu hồi gợi ý cũ. Hủy quyền nhận input trước khi kết thúc hình ảnh. | Độ rộng trường và tốc độ trở lại sau khi nhả được điều khiển riêng. |
| Dòng chảy và nhiễu | Chỉ hướng nguồn đến đích. Đứng yên khi không đổi trạng thái. | Tọa độ nhiễu theo pha, phản hồi vị trí và vận tốc con trỏ. |
| Quán tính, độ nhớt và liên tục | Giữ vị trí, vận tốc khi đổi đích, giới hạn quán tính sau nhả. | Tần số và hệ số cản tách riêng. Đảo hướng không xếp thêm tween. |
| Tán xạ, mềm biên | Viền phát sáng vừa đủ để thấy ranh giới vật liệu. | Làm nổi các dải, có mặt nạ bảo vệ vùng hướng dẫn và timeline. |
| Phân tách | Biến một nguồn thành vài thao tác liên quan. | Ba đích cố định, con trỏ hoặc phím A, B, Space. |

### Hình học, chữ và khoảng cách

* Hệ tọa độ thử 1280 × 800. Vùng quan sát rộng 956, cột tham số rộng 324. Lề chính 40, khoảng điều khiển 48, lưới cơ sở 4. Tỷ lệ khởi động theo DPI và vùng làm việc. Đây là cửa sổ kích thước cố định.
* Segoe UI 15/16 cho thao tác, Consolas 13 cho giá trị, Georgia 56 cho tên nghiên cứu. Chữ giữ nét bằng DirectWrite sau pass HLSL. Nền đậm #0C1117, chữ #E7EEED, phụ #9AAEB6, tín hiệu #8AEFCE. Đường gạch chân, vị trí và ký hiệu đồng thời thể hiện lựa chọn.
* Ở Shell cần thử nền sáng, wallpaper tương phản cao, high contrast và tỷ lệ 100/125/150/200%. Nếu chữ không đạt tương phản đặt nền đặc sau vùng chữ. Vạch phân nhánh, trục và mức đậm là các dấu hiệu cần giữ khi tắt chuyển động.
* Mục tiêu tiếp theo là làm được cùng nhiệm vụ bằng một tay và chỉ bàn phím, thứ tự focus theo vị trí, expose Name/Role/Value và Invoke/RangeValue qua [Windows UI Automation](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-uiautomationoverview). Lab chưa cung cấp cây UIA và chưa qua thử nghiệm Narrator. Phím Tab hiện duyệt chín tham số.

### Thông số thật của Lab

Mỗi thanh có giá trị p từ 0 đến 1. Xem [mã chuyển động](../src/lab.rs) và [shader](../tools/field-v01.hlsl).

| Điều chỉnh | A / B (%) | Ánh xạ |
|---|---|---|
| Mật độ | 64 / 39 | Hệ số năng lượng 0,28 + 1,75p |
| Khuếch tán | 59 / 91 | Độ rộng và độ uốn 0,63 đến 1,27 |
| Tán xạ | 68 / 83 | Cường độ biên 0,22 + 0,65p, thêm thành phần sáng bão hòa |
| Độ mềm | 52 / 27 | Độ dày cơ sở 0,012 + 0,025p trước biến thiên theo lớp |
| Dòng chảy | 52 / 85 | Pha nhân 0,16 + 0,46p |
| Quán tính | 47 / 72 | Tần số góc con trỏ 38 − 25p rad/s |
| Lực cản | 62 / 38 | Tỷ số tắt dần 0,54 + 0,58p |
| Hội tụ | 73 / 91 | Nhánh khi kích hoạt 12 + 32p rad/s |
| Tan biến | 46 / 83 | Nhánh khi thu về 9 + 27p rad/s |

Mỗi bước h = 1/240 s, gia tốc a = (đích − x)ω² − 2ζωv. Cập nhật v trước x. Tích lũy tối đa 50 ms từ mỗi lượt nhằm tránh bước nhảy khi kéo cửa sổ. Khi sai số dưới 0,0002 và tốc độ dưới 0,003 thì đưa về đúng đích và dừng vẽ. Chế độ tĩnh đưa trực tiếp tới đích, bỏ hover động và replay. Chế độ gọn bỏ một tầng nhiễu. Preset A và B lưu chín tham số. Phím Q, M, G, E là công tắc của phiên. E chờ mốc 60 Hz khi chuyển động, input có thể đánh thức sớm.

**Bài kiểm tra ngắt.** Bắt đầu replay, bấm vào trường, kéo trái rồi phải, đi qua Mẫu B và nhấn Esc trước khi thả. Không được đổi preset. Lặp lại và thả trên đích, chỉ đổi đúng một lần. Thử tương tự khi tĩnh, hiện tại bỏ bước replay. Thử mất capture, thu nhỏ và chuyển focus. Hai thao tác sau cần kiểm chứng trên ứng dụng thật.

## Những bài học có thể kiểm tra lại

Cột giữa lấy từ tài liệu của dự án, chưa đo các sản phẩm đó trên máy này. Cột cuối là đề xuất cho Aether.

| Nguồn | Chức năng được mô tả | Hướng thử |
|---|---|---|
| [Smooth của fursonek](https://github.com/fursonek/smooth) | Bar, Home, Start, chuyển cửa sổ, chế độ thử cùng taskbar và cơ chế hoàn trả. | Chạy song song trước, ghi trạng thái gốc và thử kill tiến trình trước mọi thay thế. |
| [Seelen UI](https://seelen.io/apps/seelen-ui) | Taskbar, tiling và widget. | Cô lập nhịp cập nhật widget khỏi tương tác chính và giới hạn wake-up. |
| [Cairo Desktop](https://cairoshell.com/) | Dynamic Desktop và Folder Stacks. | Giữ nguyên nguồn tệp khi kéo vào vùng tạm đến khi xác nhận đích. |
| [GlazeWM](https://github.com/glzr-io/glazewm) | Tiling, workspace và lệnh qua phím tắt. | Dùng chung mô hình lệnh cho phím, chuột và palette. |
| [Flow Launcher](https://github.com/Flow-Launcher/Flow.Launcher) | Tìm tệp, mở ứng dụng, plugin. | Gắn số thế hệ cho truy vấn, bỏ kết quả chậm, giữ lựa chọn theo ID. |
| [ExplorerPatcher](https://github.com/valinet/ExplorerPatcher/wiki/All-features) | Thay đổi cách thể hiện taskbar, nhãn và vị trí. | Làm rõ các tùy chọn có thể phục hồi. Tách phần phụ thuộc build Windows. |
| [PowerToys](https://learn.microsoft.com/en-us/windows/powertoys/) | Command Palette và FancyZones. | Thử lệnh chuyển cửa sổ sang vùng và hoàn tác bằng cùng palette. |

[Mô tả motion của Windows](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/motion) là đối chiếu cho tính định hướng. [Material](https://m3.material.io/styles/motion/overview/how-it-works) và [Apple Materials](https://developer.apple.com/design/human-interface-guidelines/materials) là nhóm đối chứng nhận diện cần dựng cùng nội dung. Chưa có kết quả thử người dùng so sánh ba hệ này.

## Danh mục tính năng dự kiến

| Giai đoạn | Thành phần | Hành vi và cách kiểm chứng |
|---|---|---|
| P0, cửa sổ độc lập | Start, tìm kiếm hợp nhất, command palette, phím tắt | Tìm ứng dụng, mở hoặc chuyển đến cửa sổ có sẵn. So thời gian, số phím và lỗi với tác vụ hiện tại. |
| P0, nền tảng | DPI, đa màn hình, khôi phục và cấu hình | Neo vào monitor theo tọa độ thật, xử lý tháo màn hình, bật lại Explorer sau lỗi khi bắt đầu thay thế. |
| P1 | Taskbar, quản lý ứng dụng, Alt+Tab, window manager, virtual desktop, workspace | Chuyển cửa sổ và quay lại tác vụ trước. Không mất focus hoặc vượt desktop do cập nhật trễ. Đo thời gian tìm lại. |
| P1 | Desktop, tệp, File Stash và clipboard | Giữ liên kết nguồn, xem trước, bỏ qua dữ liệu nhạy cảm theo chính sách, không lưu lịch sử mặc định. Thử hủy kéo và tệp đã di chuyển. |
| P2 | Khay hệ thống, Quick Settings, thông báo, media, mixer | Thử đọc thay đổi theo sự kiện, không polling khi nghỉ, cho phép quay về UI hệ thống. |
| P2 | Chụp và xử lý nội dung màn hình, tự động hóa | Tác vụ do người dùng khởi tạo, hiển thị đích và quyền trước khi ghi tệp hoặc chạy lệnh. |

Thứ tự dựa trên khả năng đo lợi ích mà ít thay đổi hệ thống. Lab hiện không ghi phím toàn cục, không đọc clipboard, không thay Explorer và không khởi chạy cùng Windows.
