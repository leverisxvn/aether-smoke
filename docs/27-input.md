# Nhập liệu và đổi tên bàn · 0.19.0

![Chọn hai từ trong ô tìm kiếm với dữ liệu minh họa](../results/input/editor.png)

Nhấn Ctrl+K trong Bar để tìm. Bấm vào chữ hoặc kéo ngang để chọn một phần nội dung. Khi chuỗi dài hơn ô, phần chữ tự trượt theo con trỏ. DirectWrite tính vị trí con trỏ theo chữ đang hiển thị.

| Thao tác | Phím |
|---|---|
| Chọn toàn bộ phần văn bản hiện ra | Ctrl+A |
| Đầu hoặc cuối dòng | Home hoặc End |
| Mở rộng vùng chọn | Shift kèm phím điều hướng hoặc Shift và bấm chuột |
| Di chuyển từng từ trong ô tìm kiếm | Ctrl+← hoặc Ctrl+→ |
| Sao chép hoặc cắt văn bản đang chọn | Ctrl+C hoặc Ctrl+X |
| Dán vào vị trí đang chỉnh sửa | Ctrl+V |
| Chọn lại kết quả và rời chế độ sửa | ↑, ↓ hoặc Tab |
| Đổi tên bàn trong kết quả tìm kiếm | F2, Enter để lưu hoặc Esc để hủy |

Khi F2, tên đã lưu được chọn sẵn. Gõ để thay toàn bộ, hoặc nhấn End để thêm chữ. Một tên bắt đầu bằng `shots:` hay `stash:` được giữ nguyên trong lúc đổi tên. Trong thư viện và khay tệp, Ctrl+A chỉ chọn phần truy vấn nhìn thấy. Trong bảng Cửa sổ, Ctrl+← và Ctrl+→ vẫn xếp cửa sổ. Khi đang sửa, Delete chỉ tác động lên chữ. Nhấn ↓ để chuyển về kết quả nếu muốn xóa mục.

## Kỹ thuật và giới hạn

Bar đọc UTF-16 từ Win32, ghép cặp surrogate và chuyển thành UTF-8. Thao tác chọn, xóa và di chuyển bám theo cụm ký tự Unicode. Giới hạn lưu vẫn là 24 giá trị Unicode cho tên bàn và 64 cho truy vấn, gồm cả tiền tố. Khi dán cụm dài quá chỗ còn lại, bỏ phần vượt giới hạn từ đầu cụm. Chữ viết có hướng hỗn hợp trái–phải chưa được kiểm chứng. Hệ thống IME quản lý chữ đang ghép. Bar đặt vị trí giao diện ghép chữ và danh sách gợi ý gần con trỏ khi bắt đầu nhập.

[Kiểm thử Rust](../results/input/rust.txt) · [Win32](../results/input/win32.txt) · [Kiểm tra lại chụp vùng](../results/input/snip.txt).

Bài thử chạy trên desktop Win32 riêng, dùng hồ sơ tạm có một bản ghi bàn giả lập và đọc lại tên thật trên đĩa sau từng lần lưu. Dùng WM_CHAR, WM_UNICHAR và WM_IME_CHAR, thao tác chuột được gửi thẳng đến HWND kiểm thử. Vẫn cần thử bộ gõ Telex và IME có cửa sổ đề xuất trên màn hình thật, nhiều mức DPI, Narrator và UI Automation. Các mốc RAM chỉ đo working set của Bar với --no-backdrop, không bao gồm Shell, trình duyệt hoặc Bridge.

Chạy lại trên Windows với Python có psutil và Pillow. Cần dùng tên tệp Aether Bar.exe như dưới đây để mở đúng chế độ.

~~~powershell
cargo test --release --locked
cargo build --release --locked
New-Item -ItemType Directory -Force out/shell
Copy-Item target/release/aether-lab.exe 'out/shell/Aether Bar.exe'
python -X utf8 tools/input-test.py
python -X utf8 tools/snip-test.py
~~~
