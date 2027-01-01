# Aether Smoke Shell 0.17 · Điều khiển

[Mở Lite](../dist/Aether%20Lite.cmd) · [Mở Shell có phục hồi](../dist/Aether%20Shell.exe)

Chọn **Điều khiển** từ menu khay, bấm vùng pin trong **Hôm nay** hoặc nhấn Ctrl+Q khi Bar nhận bàn phím. Nếu bật phím toàn cục, dùng Ctrl+Alt+Q. Khi thanh âm lượng hiện lên trong Hôm nay và không phát nhạc, biểu tượng bộ trộn bên phải cũng mở bảng này.

![Điều khiển với ba phiên minh họa](../results/controls/controls.png)

Ảnh từ Bar với `--stream-bar --compact --controls-preview --frame=294`. Tên và mức âm lượng trong ảnh là dữ liệu mẫu.

## Các điều khiển

- Bốn ô có mũi tên mở trang tương ứng trong Windows Settings. Chưa có nút kết nối Wi-Fi hoặc ghép thiết bị Bluetooth trực tiếp. **Im lặng** áp dụng cho thông báo trong Aether. **Khúc xạ** điều khiển lấy mẫu nền của Bar. Hai ô này sáng khi bật.
- Hàng đầu chỉnh đầu ra đa phương tiện mặc định của Windows. Ba hàng kế tiếp là các phiên WASAPI trên đầu ra đó. Một ứng dụng có thể có nhiều phiên. Các chấm trượt của phiên đang tắt tiếng vẫn giữ mức âm lượng. Dùng biểu tượng loa để bật tiếng. Thay đổi mức tổng từ 0 lên mức dương có thể bật lại tiếng tổng.
- Kéo trong một hàng để xem trước, thả trên rãnh cùng hàng để áp dụng. Esc hủy thao tác. Bấm tên để chọn hàng. Các phím ↑ ↓ hoặc con lăn thay đổi lựa chọn. ← → chỉnh hai điểm phần trăm. Space hoặc Enter đổi trạng thái tắt tiếng. Page Up và Page Down chuyển trang. Tab và Shift+Tab chuyển giữa hàng và các ô. F5 cập nhật danh sách.
- Tên hiển thị lấy từ tiến trình khi Windows cho phép. Không ghi danh sách phát âm thanh ra tệp. Mức âm thanh do Windows và ứng dụng quản lý.

## Cơ chế

Bar đăng ký thông báo thay đổi âm lượng tổng và thiết bị đầu ra mặc định. Hàm nhận sự kiện chỉ gửi thông điệp cho luồng cửa sổ. Khi không có thiết bị hoặc đăng ký thất bại, Bar thử lại mỗi hai giây. Việc này thay cho kiểm tra âm lượng tổng mỗi 330 ms. Các tác vụ khác của Bar vẫn có lịch riêng.

Danh sách phiên được đọc khi mở bảng, mỗi giây khi đang xem, khi nhấn F5 và sau khi chỉnh. Trong lúc giữ chuột, Bar tạm ngưng làm mới danh sách. Mỗi lần ghi, Bar tìm lại đúng mã phiên trên đầu ra mặc định. Khi mã không còn, thao tác bị từ chối. Nếu phiên đang chọn biến mất, các phím chỉnh âm lượng bị vô hiệu cho đến khi chọn lại. Đổi thiết bị trong lúc kéo sẽ hủy thao tác khi nhận được thông báo.

## Bằng chứng

[Bộ thử Rust](../results/controls/rust.txt) có 63 bài đạt, 11 bài cần chạy riêng. Trong đó [một bài WASAPI chạy riêng](../results/controls/session.txt) đã tạo phiên dùng GUID riêng với cờ không lưu, không phát âm thanh. Bài thử đăng ký bộ nhận thông báo, đặt phiên ở 37%, đọc lại bằng giao diện của chính phiên, tắt và bật lại tiếng, kiểm tra mã không hợp lệ bị từ chối. Không thay đổi âm lượng tổng hoặc âm lượng ứng dụng khác. Chưa kiểm tra rút thiết bị vật lý, phím âm lượng trên phần cứng và từng đường dẫn Settings trên các bản Windows khác nhau.

Bài thử 20 vòng gửi thông điệp riêng đến Lite trong thư mục dữ liệu tạm, xen kẽ đóng sớm và đóng sau khi bảng mở hẳn. [Nhật ký đo](../results/controls/soak.txt) ghi nhận các mẫu sau.

| Giai đoạn | Thời gian | WS lớn nhất trong mẫu | CPU toàn máy | CPU quy về một lõi |
|---|---:|---:|---:|---:|
| Thu gọn ban đầu | 4 giây | 33,06 MiB | 0,019% | 0,39% |
| Bảng mở ổn định | 5 giây | 40,49 MiB | 0,109% | 2,18% |
| Thu gọn sau 20 vòng | 4 giây | 40,51 MiB | 0,020% | 0,39% |

Mẫu cuối mỗi lượt mở đạt cao nhất 40,77 MiB. Số handle tiến trình và đối tượng GDI, USER sau 20 vòng bằng mốc sau lần đóng đầu tiên. WS sau khi thu gọn vẫn cao hơn lúc khởi động. Lấy mẫu khoảng 25 ms khi đo tĩnh. CPU tính từ thời gian user và kernel của tiến trình. Kết quả không mô tả đỉnh CPU lúc chuyển động hoặc độ ổn định sau tám giờ.

Kiểm tra chuyển bảng mở tìm kiếm qua lần chạy thứ hai và lần lượt mở chín bảng khác bằng thông điệp khay. Mỗi bảng sau tìm kiếm lấy 24 mẫu cách nhau khoảng 10 ms sau khi cửa sổ đổi tiêu đề. Hai lượt trên bản phát hành với dữ liệu tạm, chưa ghim ứng dụng.

| Chế độ | WS cao nhất lượt 1 | WS cao nhất lượt 2 |
|---|---:|---:|
| Lite | [43,03 MiB](../results/controls/lite.txt) | [42,53 MiB](../results/controls/lite2.txt) |
| Shell và Bar | [52,80 MiB](../results/controls/host.txt) | [52,80 MiB](../results/controls/host2.txt) |

Có thể bỏ sót đỉnh nằm ngoài thời điểm lấy mẫu. Một lần đo ở bản phát triển trước khi hoàn tất phím tắt đã thấy 49,80 MiB và 59,26 MiB. Chưa đủ bằng chứng để quy chênh lệch cho thay đổi mã. Không tính Bridge, renderer Chromium hoặc các ứng dụng bên ngoài. [Đỉnh RAM nhiều profile](21-eco.md) còn vượt mục tiêu. Cả hai lượt Shell phục hồi được sau khi kết thúc Bar thử và sau khi ra lệnh khởi động lại Bar bị treo. Chưa hoàn tất desktop ảo, chụp vùng màn hình, kiểm thử trợ năng và thay thế Explorer.
