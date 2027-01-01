# Aether Smoke 0.2 · Khói giữ dấu thao tác

**Phạm vi** · Bản Rust gồm Aether Lab và Aether Bar, cùng một chương trình có hai điểm mở. Cửa sổ nổi nằm trên vùng làm việc của màn hình chính. Explorer, phím Win, Alt+Tab và taskbar hệ thống giữ nguyên. Tắt bằng dấu × cuối thanh. Phím tắt của Bar chỉ có tác dụng khi nó nhận bàn phím.

## Điều rút ra từ hai video

Mốc thời gian dưới đây lấy từ hai clip công khai được liên kết trong [bài Forhanvv về Smooth](https://x.com/Forhanvv/status/2136473121112883348) và [bài của Oriel](https://x.com/tryoriel/status/2135744742616883442). Đọc thêm [mô tả mã nguồn Smooth](https://github.com/fursonek/smooth) và [trang sản phẩm Oriel](https://tryoriel.app/). Mô tả của tác giả và con số quảng bá của họ chưa được đo lại.

| Quan sát | Ứng dụng trong Bar | Giới hạn |
|---|---|---|
| Smooth 4,0–6,7 s. Nhạc nhường chỗ cho âm lượng, tin nhắn và mã. | Giữ một điểm nhìn. Sự kiện tạm thời kết thúc thì hiện lại công việc trước đó. | Đọc âm lượng, phiên nhạc Windows và tín hiệu cục bộ. Chưa lấy thông báo toàn hệ thống. |
| Smooth khoảng 8,1 s và Oriel 1,3–2,6 s. Bảng ngày mở từ thanh. | Trỏ vào giữa 280 ms để xem ngày, âm thanh, hẹn giờ, hạn mức và văn bản đã dán. Rời bảng 340 ms sẽ thu lại. Bấm để giữ. | Ngày theo đồng hồ máy. Chưa đồng bộ lịch, thời tiết hoặc danh sách việc với tài khoản. |
| Smooth 10,8 s và Oriel 7,7 s. Một truy vấn dẫn đến lệnh thực hiện được. | Ctrl+K tìm shortcut trong Start, cài đặt, cửa sổ, tính toán và hẹn giờ. Gõ `time`, `18% of 240`, `timer 10s`, `focus 25` hoặc `hẹn 5`. | Tối đa 1.024 shortcut .lnk trong hai thư mục Programs. Chưa có chỉ mục tệp, tìm nghĩa tự do hay thực thi shell từ chuỗi gõ. |
| Smooth 13,5 s và Oriel 9–10,3 s. Chuyển cửa sổ thấy trước nội dung. | Ctrl+Tab mở lưới sáu ô. Gõ để lọc tiêu đề, dùng mũi tên, Tab, cuộn và Enter. Tìm kiếm thông thường cũng có bản xem trước ở bên phải. | [DWM](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw) cung cấp nội dung. Cửa sổ được bảo vệ hoặc bị thu nhỏ có thể trống hay dừng cập nhật. Windows có thể từ chối yêu cầu đưa cửa sổ lên trước. |
| Oriel 3,8–5,1 s. Một lần bấm để lấy mã. | Ở Hôm nay, dùng Ctrl+V dán tin, nếu có đúng một mã 4–8 chữ số thì bấm sao chép. Nhận cả hai nhóm ba chữ số. | Chỉ phân tích văn bản người dùng đưa vào. Thời gian 30 giây là hạn hiển thị nội bộ, không xác định được thời hạn mã thật. |
| Oriel 6,4 s và nội dung bài Smooth. Xem hạn mức, nhận biết tác vụ cần chú ý. | AI hoặc Ctrl+J hiển thị Codex và Claude qua [đầu nối cục bộ](08-tin-hieu.md). Cảnh báo đến hạn hiện ở giữa thanh. | Cần có nguồn xuất dữ liệu. Không đăng nhập thay, không gửi lệnh phê duyệt. |
| Smooth 18,9–21,6 s. Di chuyển cửa sổ giữa màn hình và đổi màu theo nền. | Giữ thang xám và độ sáng chữ ổn định theo yêu cầu của Aether. | Kéo cửa sổ đa màn hình, đổi giao diện theo wallpaper và khay ảnh chụp còn ở lộ trình. |

## Nguyên tắc tạo hình

**Một nguồn, nhiều trạng thái.** Thông tin tạm thời xuất hiện tại vùng đang được chú ý. Mỗi tín hiệu chỉ lấn vùng ngắn ở giữa. Đồng hồ, tìm kiếm, chuyển cửa sổ và nút đóng giữ nguyên vị trí. Thứ tự hiển thị là phản hồi thao tác, mã đang chờ, âm lượng, hẹn giờ đã kết thúc, tín hiệu tác vụ, đồng hồ đếm ngược, nhạc và lời mời mở Hôm nay. Đồng hồ vẫn đếm khi một thông báo chiếm chỗ. Bấm biểu tượng AI để đọc thông báo dài hơn.

**Mật độ cho biết trọng tâm.** Bề mặt than đen, đỉnh sáng xám bạc, nền danh sách hạ một bậc. Cả ba kênh RGB của khói luôn bằng nhau. Mẫu đang chọn và kết quả nhận Enter đảo độ sáng. Chữ tên mẫu Georgia có nhịp khác phần điều khiển Segoe UI. Giá trị dùng chữ số đồng độ rộng. Vùng giữa có vệt khói dịch chuyển theo điểm chạm. Khi người dùng dừng tay, vệt lắng lại. Nút vẫn có nhãn hoặc hình riêng ở trạng thái tĩnh.

**Giữ đường lui.** Đường kéo tạo ba đích ở vị trí cố định. Nhả ngoài đích hay ấn Esc hủy lựa chọn, xoáy khí tiếp tục tan. Tua thanh dưới Lab thay đổi thời điểm của kịch bản bốn giây. Thả chuột mới tính lại phần khói từ trạng thái hạt ban đầu để tránh tính hàng trăm bước mỗi lần con trỏ dịch chuyển. Khoảng tua dài có thể khựng. Chọn A/B để đối chiếu, Space để phát và tạm dừng.

Phân cấp nhãn dựa trên [hướng dẫn chữ Windows](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography). Tham khảo [cách Apple phân vùng điều khiển và nội dung trong AppKit](https://developer.apple.com/videos/play/wwdc2025/310/). Tiêu chí đánh giá Aether là độ dễ tìm lệnh, khả năng hủy và thời gian trở lại công việc. Chưa có thử nghiệm với người dùng để kết luận về nhận diện hay so sánh chất lượng với Liquid Glass.

## Mô phỏng khói

[Plume](../src/plume.rs) sinh 320 hạt mỗi bước 1/60 giây. Vòng đệm có 380 lứa, tối đa 121.600 hạt. Mỗi hạt có vị trí, tham số biến thiên theo chiều sâu và tuổi. Lưới vận tốc 97 × 85 cộng chuyển động nổi lên, gió ngang, xoáy có bán kính hữu hạn và tác động đôi từ vận tốc con trỏ. Nội suy song tuyến tính đưa hạt sang vị trí mới. Sau khi thả, xoáy do tay tồn tại tối đa khoảng một giây nữa, vị trí các hạt đã lệch vẫn tiếp tục tiến hóa.

Mỗi lần hiển thị, hạt đóng góp vào bốn điểm lân cận trong trường mật độ 768 × 672. Lọc tách hai trục rồi ánh xạ mật độ sang độ sáng bằng hàm mũ bão hòa. Mật độ bằng 0 trả về nền. Lúc khởi tạo, mô phỏng chạy trước 325 bước nhằm cho thấy ngay một luồng đã hình thành. [Wake](../src/wake.rs) chỉ mô phỏng dải 624 × 64 của Bar. Direct2D nhận vùng nhớ điểm ảnh vừa tính và ghép chữ DirectWrite. Không có đường đọc ảnh, video hay chuỗi khung hình làm đầu vào cho khói. Các tệp MP4 và PNG là đầu ra phục vụ đánh giá.

Tham khảo [Visual Simulation of Smoke, Fedkiw, Stam và Jensen](https://physbam.stanford.edu/papers/stanford2001-01.pdf) về vai trò của xoáy nhỏ. Bản Lab dùng trường vận tốc 2D tự xây dựng và hạt vận chuyển mật độ. Chưa giải áp suất để buộc phân kỳ bằng 0, chưa mô phỏng thể tích 3D hay truyền sáng vật lý. Các thanh tán xạ và độ mềm là tham số thẩm mỹ.

| Điều khiển | Ảnh hưởng chính |
|---|---|
| Mật độ, độ lan | Độ đậm quang học, độ rộng nguồn và sự phát triển xoáy |
| Tán xạ, độ mềm | Đỉnh sáng và bán kính lọc theo mức |
| Dòng chảy | Tốc độ đối lưu của hạt và xoáy |
| Quán tính, lực cản | Tần số phản ứng và giảm chấn khi đổi hướng |
| Hội tụ, tan biến | Nhịp tăng giảm lực tương tác và suy giảm mật độ theo tuổi |

## Giới hạn còn lại

- Hỗ trợ giảm chuyển động theo Windows khi khởi chạy. M chuyển tĩnh trong Lab. Cần kiểm tra UI Automation, trình đọc màn hình, tương phản cao và chuyển DPI giữa các màn hình. Bản này chưa có đầy đủ các năng lực đó.
- Ctrl+H mở tối đa sáu đoạn văn bản do người dùng chủ động dán vào Hôm nay hoặc danh sách. Delete bỏ mục được chọn. Mã đã nhận diện tách khỏi lịch sử. Bộ nhận diện dựa trên quy tắc có thể bỏ sót mã. Tránh dán bí mật khác. Chuyển sang Lab giữ các đoạn trong bộ nhớ của phiên và mốc hẹn giờ. Đóng ứng dụng xóa phiên. Nội dung được sao chép ra clipboard vẫn do Windows quản lý.
- Lời hẹn chỉ được hiển thị khi ở Bar. Chuyển về Lab giải phóng tài nguyên Bar và ngược lại. Khi quay lại Lab trường khói được khởi tạo mới, các thông số vẫn còn.
- Chưa thay Start hay taskbar Windows. Chưa có kiểm thử tám giờ, nhận dạng mù, độ trễ đầu vào tới photon, phục hồi mất thiết bị hoặc cam kết 120/144 Hz. Xem [bản đo](07-do-luong-02.md).
