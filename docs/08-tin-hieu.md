# Nguồn dữ liệu của thanh Aether

**Từ 0.32 không cần nối gì để biết AI đã xong.** Desktop tự đọc loại sự kiện trong nhật ký phiên của Claude Code và Codex, xem [cách hoạt động](40-condensate.md#aether-biết-ai-làm-xong-bằng-cách-nào). Các cách nối bên dưới vẫn dùng được cho Bar và cho nguồn tùy chọn. Cùng một tín hiệu tới từ hai đường trong 20 giây chỉ báo một lần.

Từ 0.7, Bar có hộp thông báo riêng. Nhấn **Ctrl+N** để xem, gõ để lọc, **Enter** để mở, **Delete** để bỏ một mục, **Ctrl+R** để đánh dấu đã đọc và **Ctrl+D** để bật hoặc tắt yên lặng. Trong khi yên lặng, tín hiệu mới vẫn vào hộp. Gõ `tb: codex` trong tìm kiếm để xem các mục liên quan. Mỗi phiên giữ tối đa 32 mục trong RAM. Hết giờ được ghi một lần. Các lần nháy yêu cầu chú ý của cùng cửa sổ trong 15 giây được gộp lại. Chuyển tới cửa sổ chỉ khi chủ sở hữu còn khớp. Tín hiệu nháy phụ thuộc Windows chuyển tiếp sự kiện. Microsoft lưu ý [RegisterShellHookWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registershellhookwindow) có thể thay đổi hoặc không khả dụng. Từ 0.8, người dùng có thể bật thêm [thông báo Windows](14-bar-08.md) bằng **Ctrl+W** trong hộp thông báo. Bar chỉ đọc nội dung sau khi bật kết nối và được Windows cho phép. Dữ liệu thông báo Windows không ghi vào thư mục tín hiệu.

Bar kiểm tra thư mục `%LOCALAPPDATA%\AetherSmoke` khoảng một lần mỗi giây. Dữ liệu UTF-8 chỉ dùng để hiển thị. Không có lệnh nào được thực thi theo nội dung tệp.

| Tệp | Dữ liệu | Thời hạn nhận mẫu |
|---|---|---|
| codex.txt | Phần trăm còn lại của cửa sổ primary, số nguyên từ 0 đến 100 | 1 giờ kể từ mốc lấy mẫu |
| claude.txt | Phần trăm còn lại của cửa sổ 5 giờ | 1 giờ kể từ mốc lấy mẫu |
| inbox/*.signal | Mỗi sự kiện có mã riêng, tối đa 80 ký tự | 45 giây |
| event.txt | Bản sao sự kiện cuối cho phiên bản cũ và nhãn trên thanh | 45 giây |

Script chuyển tệp đã ghi xong vào hàng đợi, giữ tối đa 32 sự kiện chờ và cập nhật `event.txt`. Bar lấy các tệp hợp lệ, xóa tệp hàng đợi đã đọc và bỏ qua tín hiệu quá hạn. Hạn 45 giây tính cho lúc tiếp nhận. Mục đã nhận có thể xem lại trong phiên. Khi Bar đóng, các tệp có thể còn trên đĩa đến lần dọn tiếp theo. Bản sao cuối và các tệp hạn mức còn trên đĩa cho đến khi được ghi đè hoặc xóa. Chỉ gửi nhãn ngắn, tránh nội dung riêng tư, lệnh hoặc token. Cờ cần xác nhận chỉ là thông báo. Việc cấp quyền diễn ra tại ứng dụng nguồn.

## Thử không cần tài khoản

Chạy [Send-AetherSignal.ps1](../tools/Send-AetherSignal.ps1) từ gốc dự án bằng PowerShell 7. Ví dụ sự kiện dưới đây hiển thị trên thanh và thêm một mục vào hộp.

```powershell
./tools/Send-AetherSignal.ps1 -EventText 'Thử nghiệm · Đã dựng xong bản Windows'
```

Để kiểm tra bằng dữ liệu riêng biệt, chạy [test-signals.ps1](../tools/test-signals.ps1). Script tạo thư mục tạm trong `out` và tạm đặt LOCALAPPDATA **chỉ cho tiến trình thử**. Mẫu tín hiệu trong video Bar cũng không lấy từ tài khoản người dùng.

## Nối nguồn thực nếu cần

- **Codex**. Gọi script với `-CodexJsonl` và đường dẫn tệp phiên do chủ tài khoản chọn. Script chỉ xét tối đa 400 dòng cuối, lấy giá trị primary.used_percent từ bản ghi token_count có rate_limits gần nhất còn hạn. Tính phần trăm còn lại, làm tròn xuống. Mỗi lần gọi là một mẫu. Đây là bộ đọc định dạng phiên thử nghiệm, có thể cần cập nhật khi định dạng thay đổi. [Nguồn tham khảo cách Codex phân tích hạn mức](https://github.com/openai/codex/blob/main/codex-rs/codex-api/src/rate_limits.rs).
- **Claude Code**. Truyền JSON status line vào stdin của `pwsh -NoProfile -File tools/Send-AetherSignal.ps1 -ClaudeStatus`. Dùng một nhánh phụ của status line hiện tại, giữ phần in ra terminal ở nhánh chính. Script đọc rate_limits.five_hour.used_percentage nếu trường này có mặt. [Cấu trúc do Claude Code công bố](https://code.claude.com/docs/en/statusline).
- **Nguồn tùy chọn**. Với bộ đo do người dùng kiểm soát, gọi cùng script bằng `-Provider Codex -Remaining $percent` hoặc `-Provider Claude -Remaining $percent`. Chỉ truyền giá trị đã đo.
- **Tác vụ hoàn tất hoặc cần xác nhận**. Gọi script từ hook tương ứng với `-HookProvider Codex -HookEvent Stop` hoặc `-HookProvider Claude -HookEvent PermissionRequest`. Có thể hoán đổi tên nhà cung cấp và hai loại sự kiện. Hook chỉ ghi nhãn cố định. Quay lại ứng dụng nguồn để xử lý. Xem [hook Codex](https://developers.openai.com/codex/hooks/) và [hook Claude Code](https://code.claude.com/docs/en/hooks).

Chưa nối hoặc sửa cài đặt thật của công cụ nào. Kết quả kiểm tra sử dụng JSON giả lập. Với tài khoản không gửi thông tin về hạn mức, giao diện vẫn cho biết chưa kết nối.
