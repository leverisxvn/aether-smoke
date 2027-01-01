# Aether Bar 0.3 · Từ khói đến thao tác

[Mở thanh nổi](../dist/Aether%20Bar.exe) · [Xem bản trình diễn](../results/v03/Aether-Bar.mp4) · [Lượt đo 1](../results/v03/summary.csv) · [Lượt đo 2](../results/v03/repeat/summary.csv)

## Thử bằng một cử chỉ

1. Rê vào vùng giữa thanh. Sau khoảng 250 ms, bảng Hôm nay hình thành từ vị trí này. Bấm một lần để giữ bảng. Nếu đang xem tạm, rê sang biểu tượng khác trong khoảng 105 ms để đổi bảng. Rời đi khoảng 340 ms thì bảng thu lại.
2. Giữ chuột trái ở giữa và kéo lên. Hướng khói đi theo tay, dòng giữa thanh báo lệnh sẽ nhận khi thả. Thả trên nút **25 phút** để bắt đầu. Kéo ngược về thanh hoặc nhấn **Esc** để hủy.
3. Khi chưa có hạn mức AI, có thể kéo ngang ngay trên dải khói để chọn từ 1 đến 60 phút. Cũng có thể kéo thẳng từ thanh tới dải này rồi thả. Trước khi thả, phần khói đặc biểu thị lựa chọn. Sau khi thả, chiều dài đó biểu thị tỉ lệ thời gian còn lại. Nhấp phải ở giữa thanh để tạm dừng hoặc tiếp tục. **+5 phút** giữ nguyên trạng thái tạm dừng.
4. Nếu đã nối nguồn hạn mức, hàng này hiện Codex và Claude. Vẫn có ba nút hẹn nhanh. Chọn **Ctrl+K**, gõ `hẹn 36` và Enter để hẹn chính xác 36 phút. Với một tín hiệu tác vụ đang hiện ở giữa, rê vào đồng hồ để tới Hôm nay.

## Cách Bar chọn thông tin

Vùng giữa dành cho phản hồi gần nhất. Thứ tự ưu tiên là thông báo thao tác, mã vừa dán, thay đổi âm lượng, hết giờ, tín hiệu tác vụ, phiên tập trung, nhạc và ngày. Tín hiệu ngắn nhường chỗ cho công việc trước đó khi hết hạn. Bộ đếm dùng thời gian đơn điệu nên vẫn tiếp tục khi nội dung giữa thanh thay đổi.

| Thao tác khi Bar nhận bàn phím | Kết quả |
|---|---|
| Ctrl+K | Tìm ứng dụng, cửa sổ, cài đặt hoặc lệnh. Thử `18% of 240` rồi Enter để sao chép 43.2. |
| Ctrl+Tab | Lọc cửa sổ theo tên. Dùng phím mũi tên và Enter để chuyển. |
| Ctrl+V tại Hôm nay | Xem trước kết quả tính hoặc lệnh hẹn giờ. Cần bấm xác nhận để sao chép hoặc bắt đầu. Mã nhận diện được có nút sao chép riêng trong tối đa 30 giây. |
| Ctrl+H | Xem tối đa sáu đoạn văn bản đã chủ động dán trong phiên. Delete bỏ mục đang chọn. |
| Ctrl+J | Xem [tín hiệu cục bộ](08-tin-hieu.md). Cần có dữ liệu do người dùng cấp. |
| Ctrl+L hoặc biểu tượng khói | Về Lab. Thời gian và danh sách văn bản thường được giữ trong phiên. |
| Esc | Hủy kéo, xóa truy vấn hoặc thu bảng tùy trạng thái. Dấu × ngoài cùng bên phải thoát Bar. |

Bar chỉ đọc clipboard khi dán. Mã nhận diện được không đi vào danh sách sáu mục. Nhận diện dựa trên quy tắc chữ số và từ khóa, có thể bỏ sót. Thời hạn 30 giây chỉ áp dụng trong Bar. Khi bấm sao chép, Windows quản lý nội dung clipboard. Tránh dán bí mật vào thanh. Chương trình không đăng ký phím tắt toàn cục, không tự đăng nhập tài khoản và không sửa taskbar.

## Vì sao có chiều sâu

Từ [Smooth](https://x.com/Forhanvv/status/2136473121112883348) và [Oriel](https://x.com/tryoriel/status/2135744742616883442), Bar giữ một điểm nhìn cho trạng thái ngắn và đặt lệnh gần thông tin. Có [bảng đối chiếu từng đoạn video](06-khoi-va-thanh-aether.md) ở bản 0.2. [Meet Liquid Glass tại WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/) mô tả vật liệu thích ứng, cách ánh sáng chuyển động và cách phân biệt lớp điều khiển với nội dung. Sáu thành phần dưới đây là lựa chọn thiết kế riêng của Aether. Chúng cùng đóng góp vào một lần ghép hình. Con số sáu không phải quy chuẩn của Apple.

| Thành phần | Dấu hiệu có thể kiểm tra |
|---|---|
| 1. Mật độ | Khói lan từ vị trí được gọi. Chỗ đủ đặc mới hiện chữ và nhận chuột. |
| 2. Nền xuyên qua vật liệu | Alpha riêng cho từng điểm ảnh. Đặt cửa sổ sáng rồi tối sau Bar để thấy nền ảnh hưởng lên thân và mép khác nhau. |
| 3. Bóng tiếp xúc | Bóng đặt ba cụm nổi trên desktop. Rãnh âm thanh và vùng văn bản nằm thấp hơn nút. |
| 4. Lòng khói | Sợi khói, độ đục và quán tính khác nhau theo vị trí. Dải thời gian dùng chính mật độ để thể hiện lượng còn lại. |
| 5. Viền và bề mặt | Độ cong, hướng sáng và khoảng cách tới con trỏ tạo viền sáng di chuyển. Nút nhô lên khi tới gần và lún khi nhấn. |
| 6. Chữ và đích thao tác | DirectWrite dựng chữ ở DPI thật. Khi đổi thời lượng hoặc dán mã, chỉ hàng thay đổi cần kết tụ lại. |

[Trường khói](../src/wake.rs) vận chuyển mật độ, sợi mảnh và tác động của tay trên lưới 210 × 153, khoảng cách ba đơn vị độc lập DPI. [Bộ dựng](../src/material.rs) dùng hàm khoảng cách có dấu cho viền và bóng. Khi đổi bố cục, một kênh độ sáng trước lúc vẽ chữ giữ hình khối cũ trong thời gian ngắn. [Luật tương tác](../src/bar.rs) chỉ nhận đích trong bảng khi mật độ vượt 0,86 và mức hiện vượt 0,78. Khi Windows tắt chuyển động giao diện lúc khởi chạy, Bar đưa các giá trị này về đích ngay. Phím tắt vẫn dùng được.

Cửa sổ dùng [WS_EX_LAYERED](https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features#layered-windows) và [UpdateLayeredWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatelayeredwindow) với BGRA nhân sẵn alpha. Đây là cách dựng 2,5D trên CPU. Bản này chưa tính thể tích 3D, khúc xạ hoặc làm mờ nội dung desktop phía sau. Bar không chụp desktop làm vật liệu. Khói không dùng ảnh hay phim đầu vào. [Video](../results/v03/Aether-Bar.mp4) dùng cùng mã dựng, kịch bản con trỏ và nền thử do [chương trình](../src/bar_demo.rs) sinh. Pin, âm lượng, hạn mức và mã là dữ liệu mẫu. Video không quay phiên làm việc thật.

## Kết quả trên Windows

Máy thử Windows 11, Core i7-13650HX, 20 CPU logic, 1920 × 1200, 165 Hz, DPI 125%. Bar đứng riêng, không mở Lab cùng lúc. Kích thước logic 624 × 452, bộ đệm 780 × 565 điểm ảnh. Mỗi cặp số tương ứng lượt 1 / lượt 2.

| Phép đo | Nghỉ 8 giây | Chuyển bảng liên tục 14 giây |
|---|---:|---:|
| RAM thường trú trung bình, MiB | 38,93 / 39,97 | 45,72 / 45,33 |
| Bộ nhớ riêng đã cam kết trung bình, MiB | 16,92 / 16,42 | 22,62 / 23,58 |
| Đỉnh RAM thường trú quan sát, MiB | 40,02 / 41,11 | 48,53 / 46,32 |
| CPU toàn máy, % | 0,00 / 0,10 | 3,59 / 3,93 |
| CPU quy về một lõi logic, % | 0,00 / 1,99 | 71,78 / 78,56 |
| Engine GPU 3D bận nhất của tiến trình, % | 0,00 / 0,08 | 0,80 / 0,62 |
| Tổng lần vẽ | 1 / 32 | 830 / 828 |
| Khoảng khung p50, ms | — | 16,97 / 16,99 |
| Khoảng khung p95, ms | — | 17,31 / 17,65 |
| Khoảng khung p99, ms | — | 17,80 / 18,91 |
| Vẽ và gửi khung p95, ms | — | 16,44 / 17,63 |

Bộ đo chạy một cửa sổ Win32 thật, dùng đồng hồ của ứng dụng cho [khoảng khung](../results/v03/motion.csv.frames.csv) và bộ đếm Windows cho [tài nguyên tiến trình](../results/v03/motion-process.csv). Kịch bản di chuyển con trỏ nội bộ, đổi bảng hai lần mỗi giây, bỏ 500 ms đầu khi tính phân vị. Đo bộ nhớ và CPU khoảng nửa giây một lần, bỏ giây đầu khi tính trung bình. GPU là trung bình giá trị lớn nhất của các engine 3D có cùng PID trong mỗi lần lấy mẫu, chưa tính mọi chi phí của DWM. Khi nghỉ, cập nhật hệ thống vẫn có thể đánh thức Bar. Giá trị CPU 0,00 phản ánh độ phân giải của bộ đếm.

Khoảng khung được tính giữa các lần bắt đầu vẽ. Thời gian vẽ kết thúc khi ứng dụng gửi khung cho Windows và cập nhật xem trước. Chưa đo độ trễ từ tay tới ánh sáng màn hình. Khoảng khung p95 vượt 16,67 ms trong cả hai lượt. Chưa xác nhận mức 60 Hz đều, 120–165 Hz, tải kéo dài tám giờ hoặc máy chỉ có iGPU.

## Phạm vi đã kiểm tra

- 22 kiểm thử Rust qua `cargo test --release --locked`, gồm ngưỡng nhận chuột, đảo hướng, kéo chọn phút, giữ tạm dừng khi cộng giờ, hiển thị tĩnh và alpha ở tỉ lệ 150%. Đã chạy định dạng và Clippy với cảnh báo là lỗi.
- [Bốn kịch bản kéo và hủy](../results/v03/gestures.txt) gửi thông điệp tới đúng cửa sổ thử tại DPI 125%. [Chuyển cửa sổ](../results/v03/switch-test.txt) tìm tiêu đề duy nhất, khôi phục và kích hoạt Lab đang thu nhỏ. Hình xem trước DWM của từng ứng dụng, nhất là nội dung được bảo vệ, chưa được xác minh đầy đủ.
- [24 lần đổi Bar và Lab](../results/v03/transitions.csv) trong một tiến trình. Đỉnh RAM quan sát của cả phiên là 55,59 MiB. Đây là bài thử khác với Bar độc lập.
- Bộ thử tín hiệu dùng dữ liệu tổng hợp cho Codex và Claude. Chưa kiểm tra bằng tài khoản cá nhân.
