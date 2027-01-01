# Thử đăng nhập thẳng vào Aether

Bài thử này trả lời một câu hỏi: **không có Explorer thì Windows còn chạy đến đâu?** Từ 0.39, Aether có khay hệ thống riêng và nhận các phím Win. Bài thử cho biết còn thiếu gì.

Làm trên một tài khoản Windows riêng. Tài khoản chính không bị đổi gì.

## Chuẩn bị

1. Lưu và đóng mọi việc đang làm.
2. Mở **Cài đặt → Tài khoản → Người dùng khác → Thêm tài khoản**. Chọn tạo người dùng **không có tài khoản Microsoft**. Để loại **Tiêu chuẩn**.
3. Chép `Aether-Smoke-1.10.0-Core-Windows-x64.zip` vào `C:\Users\Public\Aether` rồi giải nén ở đó. Tài khoản mới không đọc được thư mục của tài khoản chính.

## Đặt shell

Đăng nhập tài khoản mới, chờ Windows chuẩn bị xong, mở PowerShell trong thư mục vừa giải nén và chạy:

```powershell
& ".\Aether Shell.exe" --seat
```

Đọc hộp thoại, bấm **Có**, rồi đăng xuất và đăng nhập lại tài khoản đó.

## Kiểm

Mở PowerShell từ ô tìm của Aether và chạy:

```powershell
powershell -ExecutionPolicy Bypass -File .\login-check.ps1
```

Nó mở vài thứ, ghi được hay không vào `C:\Users\Public\Aether\login-check.txt`. Nó không đọc tệp cá nhân và không đổi cài đặt nào. Phần cần mắt nhìn:

| Thử | Mong đợi |
|---|---|
| Màn chào khi đăng nhập | Biến mất trong vài giây |
| Phím Win | Mở Start của Aether |
| Win+E, Win+S, Win+A, Win+N, Win+V, Win+D, Win+T, Win+Tab, Win+Shift+S | Mở đúng phần của Aether |
| Win+R, Win+X, Win+I, Win+P, phím âm lượng | Mở đúng phần của Aether, âm lượng đổi |
| Mở rồi thu nhỏ một cửa sổ | Về dock, bấm icon thì hiện lại |
| Âm lượng, Wi-Fi, sạc, UniKey | Vẫn dùng được |
| Mũi tên ở góc dưới bảng Điều khiển | Hiện icon khay. Bấm trái, bấm phải đều tới ứng dụng |
| Lời nhắn của ứng dụng ở khay | Vào danh sách thông báo của Aether |

## Trở về

- Ngay lập tức: **Ctrl+Alt+F10**.
- Hẳn luôn: chạy `& ".\Aether Shell.exe" --unseat`, rồi đăng xuất.
- Màn hình đen, không bấm được gì: **Ctrl+Shift+Esc → Chạy tác vụ mới → `explorer.exe`**. Hoặc **Ctrl+Alt+Del → Đăng xuất** và vào tài khoản chính. Từ đó xóa tài khoản thử là xong.
