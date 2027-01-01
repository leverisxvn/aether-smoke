# Aether Smoke Shell 0.16 · Ứng dụng ghim

[Mở Lite](../dist/Aether%20Lite.cmd) hoặc [Shell có phục hồi](../dist/Aether%20Shell.exe). Hai chế độ dùng chung danh sách ghim. [Hướng dẫn khay hệ thống và tệp](22-shell.md).

![Thanh ứng dụng và bảng cửa sổ](../results/shelf/rail.png)

Hình được dựng bằng Bar với `--stream-bar --compact --shelf-preview --frame=1190`. Tên cửa sổ và danh sách ứng dụng là dữ liệu minh họa. Ô đen thay cho ảnh thu nhỏ DWM trong bản xuất ngoại tuyến. Biểu tượng lấy từ tệp ứng dụng trên máy.

## Dùng thanh ứng dụng

Mở bảng **Cửa sổ** bằng biểu tượng hai hình chữ nhật. Bấm ghim trên một thẻ hoặc chọn thẻ rồi nhấn Ctrl+P. Có tối đa năm vị trí. Thanh giữa nhường chỗ cho âm lượng, mã xác nhận và thông tin đang cần chú ý. Khi đang nghe nhạc hay hẹn giờ, mở bảng Cửa sổ để truy cập lại ứng dụng ghim.

| Thao tác | Tác dụng |
|---|---|
| Rê chuột lên biểu tượng | Tên tệp thực thi và phím tắt thế chỗ đồng hồ. Tối đa ba chấm cho biết số cửa sổ đang mở. |
| Bấm trái hoặc Ctrl+F1 đến Ctrl+F5 | Chuyển tới ứng dụng. Nếu ứng dụng đang ở trước, chuyển sang cửa sổ kế tiếp. Nếu đã đóng, thử mở lại. |
| Chuột phải hoặc Ctrl+Shift+F1 đến F5 | Hiện riêng cửa sổ của ứng dụng để chọn, tìm, xếp hoặc thu nhỏ. |
| Giữ con trỏ trên biểu tượng có nhiều cửa sổ khi Bar thu gọn | Sau khoảng 420 ms, xem nhanh nhóm cửa sổ. |
| Bấm giữa | Yêu cầu mở thêm phiên. Ứng dụng có thể dùng lại phiên cũ. |
| Kéo ngang giữa hai biểu tượng | Đổi thứ tự, ghi lại sau khi thả. |
| Shift + chuột phải | Gỡ ghim, kể cả khi ứng dụng đã đóng. |

Các phím tắt này dùng khi Bar đang nhận bàn phím. Chúng không chiếm phím toàn cục của Windows. Bấm biểu tượng Cửa sổ để trở lại toàn bộ danh sách. F5 cập nhật danh sách khi cửa sổ thay đổi.

## Lưu trữ và giới hạn

- Lưu tại `%LOCALAPPDATA%\AetherSmoke\shelf-v1.bin`, bảo vệ bằng DPAPI. Không lưu tiêu đề cửa sổ hay câu lệnh. Nếu tệp hỏng, không ghi đè. Chế độ phục hồi bỏ qua danh sách này.
- Dùng cơ chế mở lại của workspace. Với ứng dụng desktop, kiểm tra lại đường dẫn, kích thước và thời điểm ghi trước khi chạy không đối số. Đây không phải xác thực chữ ký. Sau cập nhật có thể phải ghim lại. Một số tiến trình hệ thống, trình thông dịch và Explorer không hỗ trợ ghim theo cách này.
- Nhóm dựa trên định danh ứng dụng hoặc đường dẫn tệp thực thi. Nhiều profile chung một trình duyệt có thể chung nhóm. Để khôi phục đúng profile, tab và nhóm tab, dùng workspace với Aether Sessions. Tính năng ghim không tạo bản sao phiên trình duyệt.
- Khi Windows báo tạo, đóng hoặc kích hoạt cửa sổ, Bar cập nhật các chấm trạng thái. Biểu tượng từ EXE được lưu đệm theo đích dựng hình. Nếu tệp không chứa biểu tượng dùng được, Bar hiển thị hai ký tự đầu. Bản đóng gói Store chưa được thử trên nhiều ứng dụng.

## Kiểm thử bản release

| Cấu hình | WS lúc đầu (MiB) | WS cao nhất trong mẫu (MiB) |
|---|---:|---:|
| [Lite với hai mục ghim](../results/shelf/windows.txt) | 33,37 | 48,07 |
| [Lite, chưa ghim](../results/shelf/lite.txt) | 32,59 | 47,58 |
| [Shell và Bar, chưa ghim](../results/shelf/host.txt) | 42,21 | 58,04 |

Phép đo có ghim dùng hai chương trình thử đã đóng và 306 mẫu, khoảng cách yêu cầu 10 ms, trong chín lệnh chuyển bảng. 48,07 MiB tương đương khoảng 50,41 MB thập phân. Hai phép đo chưa ghim dùng kịch bản 0.15, lấy 24 mẫu sau khi nhận đúng tiêu đề mỗi bảng từ thứ hai. Khác cửa sổ lấy mẫu, chưa thể quy mức chênh lệch cho chi phí ghim. Mỗi cấu hình chạy một lượt. Không ép giới hạn bộ nhớ, không tính ứng dụng bên ngoài hoặc Bridge và Chromium. [Kết quả đa profile gần nhất](21-eco.md) vẫn vượt mục tiêu khi lưu và khôi phục.

Bài thử ghim tạo hai ứng dụng Win32 riêng trong thư mục tạm, gửi thông điệp tới bản Lite thử ở DPI 100%. Đã kiểm tra ghim từ hai thẻ, đổi thứ tự, mở đúng chương trình sau khởi động lại, mở thêm cửa sổ, mở bảng nhóm, chuyển hai chiều, phát hiện thay đổi thời điểm ghi và bỏ cả hai ghim. Để kiểm tra vòng chuyển, bài thử thu nhỏ hai cửa sổ và gửi định danh cửa sổ trước đó tới Bar. Cả hai lượt đều quan sát thấy cửa sổ còn lại lên trước, không phát sinh tiến trình thứ ba. Lần thử ban đầu chỉ gửi thông điệp nhấp khi ứng dụng khác giữ tiêu điểm không xác nhận được chuyển tiêu điểm. Chưa chứng minh chuyển tiêu điểm trong mọi hoàn cảnh, xem nhanh bằng rê chuột thật hay nhiều mức DPI.

[60 bài Rust đạt, 10 bỏ qua](../results/shelf/rust.txt). Clippy release sạch với -D warnings. Shell đã mở lại Bar ở chế độ phục hồi sau lỗi và khởi động lại sau 6,78 giây khi cố ý treo Bar thử. Gói WindowsApp kiểm tra thành công. Chưa hoàn tất thay thế Shell, quản lý desktop ảo, kiểm chứng sử dụng dài giờ và tối ưu đỉnh RAM phiên web.
