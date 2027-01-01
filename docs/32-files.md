# Aether Files · 0.24

Bấm logo khói ở đầu Bar để vào Tệp. Bấm phải kính lúp cũng mở Tệp. Bấm phải biểu tượng cửa sổ để thu gọn các cửa sổ của desktop hiện tại, bấm lần nữa để khôi phục các cửa sổ còn thu nhỏ. Aether kiểm tra lại chủ sở hữu và desktop trước khi tác động. Cửa sổ đã thu nhỏ trước thao tác không tham gia.

![Aether Files với dữ liệu mẫu](../results/files/folder.png)

| Trong Bar | Thao tác |
|---|---|
| Ctrl+E | Thư mục cá nhân và ổ đĩa cố định |
| Ctrl+D | Tệp trên Desktop. Trong Thông báo, phím này vẫn dành cho chế độ yên tĩnh |
| Ctrl+M | Hiện desktop hoặc trả lại cửa sổ |
| Ctrl+F, chọn kết quả rồi Ctrl+Enter | Duyệt thư mục chứa ngay trong Bar |
| Gõ, ↑ ↓, Enter | Lọc, chọn và mở. Hỗ trợ bộ lọc ext, age, type và in của 0.23 |
| F4, F5 | Lên một cấp, đọc lại |
| Ctrl+N, F2 | Tạo thư mục, đổi tên. Enter xác nhận và Esc hủy nhập |
| Ctrl+C hoặc Ctrl+X, sau đó Ctrl+V | Chép tệp hoặc di chuyển mục vào thư mục đang mở. Bộ nhớ tạm của Aether tách khỏi clipboard Windows |
| Ctrl+L | Mở Lab |

Nếu đã bật phím toàn cục từ menu khay, Ctrl+Alt+E, Ctrl+Alt+D và Ctrl+Alt+M lần lượt mở Tệp, mở thư mục Desktop và thu gọn hoặc khôi phục cửa sổ. Phím có thể đã bị ứng dụng khác chiếm.

## Phạm vi

Đọc thư mục, tạo, đổi tên, sao chép và di chuyển thực hiện trên luồng riêng trong Bar. CopyFileW từ chối ghi đè và MoveFileW từ chối đích đã tồn tại. Chờ thao tác hoàn tất trước khi thoát. Nếu xảy ra lỗi, nhấn F5 để kiểm tra lại trước khi thử lại. Aether không có hàng đợi thao tác tệp bền vững sau khi thoát.

Duyệt thư mục cục bộ với giới hạn 8.000 kết quả từ 8.001 mục đầu tiên, bỏ qua mục ẩn, hệ thống và điểm chuyển hướng. Desktop chuyển hướng qua liên kết hoặc đám mây có thể không truy cập được. Thư mục đứng trước tệp. Chỉ mở trực tiếp loại tài liệu được phép qua ứng dụng mặc định. Chưa hỗ trợ chép cây thư mục, xóa vào thùng rác, chọn nhiều, SMB hoặc thay toàn bộ hộp thoại mở và lưu. Chưa thay desktop biểu tượng hay đăng ký làm shell đăng nhập.

## Kiểm tra

[Core](../results/files/Core.txt) và [Sessions](../results/files/Sessions.txt) có kiểm thử ghi và đối chiếu dữ liệu thật trong thư mục tạm. [UI Automation](../results/files/client.txt) kiểm tra thanh công cụ, lọc và quay lại danh sách gốc. [Lite](../results/files/lite/run.txt) và [Shell](../results/files/shell/run.txt) chạy trên desktop Win32 tách biệt không có khay Explorer. Thử chuyển qua các chế độ, mở Tệp và Desktop, thu gọn và khôi phục HWND mẫu. Working set lấy mẫu có thể bỏ sót đỉnh ngắn và tính trùng trang chia sẻ. Chưa thử thư mục rất lớn, chép tệp nặng hoặc so hiệu năng trực tiếp với WacOS.

Theo [README WacOS](https://github.com/renzyxreal/WacOS#readme), WacOS chạy trên Windows, có Finder, Dock, giao diện cho ứng dụng khác và phím thoát khẩn cấp để gọi lại Explorer. [Lịch sử phát hành](https://github.com/renzyxreal/WacOS/releases) mô tả thêm thao tác hàng loạt và hàng đợi có hoàn tác. Aether ưu tiên thử nghiệm các thay đổi có thể khôi phục và đo được trước khi thay từng phần của Windows.
