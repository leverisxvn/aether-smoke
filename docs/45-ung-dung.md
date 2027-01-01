# Ứng dụng của Aether: học từ ai, làm khác chỗ nào

Viết ngày 31/12/2026. Bổ sung cho [định hướng](44-dinh-huong.md) và thay dòng "không viết lại Notepad, Task Manager" ở đó. Yêu cầu mới: thay toàn bộ ứng dụng mặc định của Windows bằng Rust, nhẹ và đẹp hơn, và phải đọc các dự án cùng loại trước khi làm.

Mình đọc README, tài liệu và cách tổ chức của các dự án dưới đây để hiểu kỹ thuật. **Không chép dòng mã nào**, kể cả ở dự án có giấy phép cho phép. Số của họ do chính họ công bố, mình chưa kiểm lại, và cách đo khác nhau nên không đem so trực tiếp với số của Aether.

## Học được gì

| Loại | Dự án | Điều đáng học | Aether làm thế nào |
|---|---|---|---|
| Cả bộ | [WinRust](https://github.com/Lemxy/WinRust) | Mỗi việc một chương trình nhỏ, ngủ khi không có sự kiện. Có trang Khởi động trong trình quản lý tác vụ, cách ly tệp rác 30 ngày | Một tệp chạy cho mọi ứng dụng, mỗi cửa sổ một tiến trình. Đã thêm trang Khởi động. Chưa làm dọn rác |
| Tệp | [HyperDiskUsage](https://github.com/automationjp/HyperDiskUsage), rustyfiles | Đọc thư mục từng mẻ lớn, chia việc cho nhiều luồng, giao diện không bao giờ chờ ổ đĩa | Đọc mẻ 128 KB bằng cửa chính thức của Windows, tìm và cân thư mục song song |
| Tệp | [MTT File Manager](https://github.com/mttamurex/mtt-file-manager-rust) | Hình thu nhỏ cho thứ đang nhìn thấy trước, giới hạn cỡ hình | Giống vậy. Hoàn tác đi qua thùng rác của Windows nên tắt app vẫn lấy lại được |
| Tệp | [Search+](https://github.com/3RUC3L33/Search_Plus) | Đọc thẳng bảng tệp của ổ đĩa để tìm tức thì | **Cố ý không làm.** Cách đó cần quyền quản trị. Aether dùng chỉ mục tên của riêng mình và quét song song |
| Tệp | [ZManager](https://github.com/PerkyZZ999/ZManager) | Chép tệp bằng hàm của Windows, tạm dừng được | Chép bằng chính cơ chế của Windows, có hỏi khi trùng tên |
| Giấy | [microsoft/edit](https://github.com/microsoft/edit) | Bộ đệm có khe, quét dấu xuống dòng bằng lệnh SIMD, đếm thế hệ để biết đã sửa hay chưa | Cùng ý tưởng về SIMD, thêm bản nháp tự lưu để mất điện không mất chữ |
| Máy | [rtm](https://github.com/dofastted/rtm) | Một lần hỏi hệ thống cho cả danh sách, bộ đếm chậm chạy riêng, ẩn thì dừng hẳn | Giống vậy. Gộp tiến trình con vào ứng dụng, nói "đóng nhẹ nhàng" trước khi "buộc dừng" |
| Máy | [Argus](https://github.com/Ray-lea/Argus) | Hỏi nhân Windows một câu cho cả danh sách. Chỉ rõ ai giữ tệp, sửa dịch vụ, mạng từng tiến trình qua một dịch vụ quyền cao, nhiệt độ qua một driver có chữ ký | Cùng câu hỏi đó cho danh sách. Ai giữ tệp và dịch vụ có từ 1.10. Mạng từng tiến trình hỏi thẳng Windows, không cần dịch vụ quyền cao. **Không làm** nhiệt độ, vì nó cần driver |
| Máy | [bottom](https://github.com/ClementTsang/bottom) | Biểu đồ dễ đọc trong diện tích nhỏ | Biểu đồ chung cho cả cửa sổ |
| Ảnh | [oculante](https://github.com/woelper/oculante) | Nạp trước ảnh bên cạnh, xem thông tin ảnh | Giống vậy, dùng bộ giải mã của Windows nên không kèm thư viện ảnh |
| Phim | [FastPlay](https://github.com/calvinsturm/FastPlay) | Giải mã trên card, âm thanh giữ nhịp, bỏ việc cũ khi tua | Dùng bộ phát của Windows: không kèm FFmpeg, đổi lại chỉ mở được định dạng Windows biết |
| Tính | [fend](https://github.com/printfn/fend) | Giữ số bằng phân số nên `1/3 × 3` đúng bằng 1, và nói rõ khi nào số đã làm tròn. Đơn vị nằm trong một bảng dữ liệu | Cùng ý: phân số 128 bit, hết chỗ mới chuyển sang số thực. Dấu ≈ chỉ hiện khi có làm tròn |
| Tính | [NoteCalc 3](https://github.com/bbodi/notecalc3) | Mỗi dòng có đáp số ngay, dòng dưới dùng được dòng trên | Giống vậy. Sửa một dòng thì mọi dòng dựa vào nó đổi theo |
| Tính | [Numbat](https://github.com/sharkdp/numbat), [Insect](https://github.com/sharkdp/insect) | Coi thứ được đo là một kiểu, cộng kg với m là lỗi và báo bằng câu dễ hiểu | Mỗi đơn vị là một dòng gồm giá trị và số mũ. Thêm đơn vị mới chỉ là thêm một dòng |
| Quay | [wcap](https://github.com/mmozeiko/wcap), [windows-capture](https://github.com/NiiightmareXD/windows-capture) | Hình không rời card đồ họa. Tệp ghi theo mảnh để mất điện vẫn còn | Bỏ hẳn bước shader: khối video của card cắt, thu nhỏ và đổi màu một lần. Hình giữ tới khi biết nó đứng bao lâu. Quay xong tự xếp lại tệp cho phần mềm dựng phim mở được |

## Chỗ Aether cố ý khác

1. **Không cần quyền quản trị** cho bất cứ ứng dụng nào. Đổi lại, tìm toàn ổ đĩa lần đầu chậm hơn cách đọc thẳng bảng tệp.
2. **Tự vẽ lấy.** Chữ, bảng và khói đi qua một bộ vẽ riêng chạy bằng CPU, chỉ vẽ khi có gì đổi. Driver đồ họa của card không bị nạp vào ứng dụng, trừ khi xem phim hoặc quay. Đây là lý do RAM thấp.
3. **Không gì mất hẳn.** Xóa là vào thùng rác, nháp tự lưu, bản quay dở cứu lại được.
4. **Một vật liệu.** Cùng khói, cùng ba bán kính, cùng một viền sáng theo tay ở mọi cửa sổ.
5. **Hiểu cách người Việt viết số.** `500k`, `2,5tr`, `2 tỷ`, `3 chỉ`, `2 tạ + 5 yến`, dấu phẩy thập phân, `15% của 2 tỷ`.
6. **Không thay thế âm thầm.** Bấm đúp một tệp vẫn mở ứng dụng cũ cho tới khi bạn tự chọn Aether.

## Máy hỏi Windows bằng cửa nào

Nguyên tắc: thử mọi cửa, đo từng cái, rồi lấy cửa gần gốc nhất **mà nhanh**. Thấp nhất không phải lúc nào cũng nhanh nhất. Số dưới đây đo trên máy này ngày 31/12/2026 với khoảng 248 tiến trình.

| Cần biết | Cửa được chọn | Mất | Cửa khác đã thử |
|---|---|---:|---|
| Mọi tiến trình: CPU, RAM, **đĩa thật** | `NtQuerySystemInformation`, một câu. Từ Windows 11 24H2, số byte đĩa nằm ngay sau phần luồng của mỗi tiến trình | 1,8 ms | Mở từng tiến trình: cũng 1,8 ms mà 110 trong 244 cái từ chối |
| Mạng của từng tiến trình | `NtQueryInformationProcess` số 114, chỉ cần quyền xem hạn chế | 0,23 ms cho 138 cái chịu trả lời | Theo dõi sự kiện mạng của nhân (ETW): cần quyền quản trị |
| Tổng mạng | Hỏi thẳng card mạng, `GetIfEntry2` | 0,02 ms | Bộ đếm hiệu năng (PDH): 0,91 ms |
| Tổng đĩa | Hỏi thẳng ổ đĩa, `IOCTL_DISK_PERFORMANCE`, không xin quyền nào | 0,008 ms | PDH: 0,16 ms, ra cùng một số |
| GPU của từng tiến trình | PDH, một câu cho 474 dòng | 0,7 ms | Hỏi thẳng driver (D3DKMT): 0,19 ms cho **mỗi** câu, mà cần hàng trăm câu |
| Dịch vụ | `EnumServicesStatusExW`, một câu cho 299 dịch vụ | 0,9 ms | |
| Ai giữ tệp | Restart Manager, một câu cho 1.000 tệp | 49 ms | Hỏi hệ thống tệp: 16 ms cho **mỗi** tệp. Vẫn dùng cách này cho thư mục, thứ mà Restart Manager không biết |

- Số 114 và phần nằm sau luồng **không có trong tài liệu chính thức** về hai lời gọi này. Windows đổi chúng thì Aether nhận ra: cột Đĩa quay về *Đọc ghi*, cột Mạng hiện ổ khóa.
- Aether không mở game và phần chống gian lận để hỏi mạng, không sao chép tay nắm tệp của tiến trình khác, không cài driver hay dịch vụ.

## Đo được gì

Cửa sổ thật trên một màn hình thử riêng, ngày 31/12/2026, máy có Intel UHD và NVIDIA. RAM là phần riêng của ứng dụng. Cột đầu tính từ lúc gọi chương trình tới lúc thấy cửa sổ.

| | Hiện sau | RAM riêng |
|---|---:|---:|
| Tính | 52–56 ms | 5,5 MiB |
| Quay | 45–48 ms | 5,9 MiB |
| Giấy | 43–59 ms | 7,1 MiB |
| Tệp | 51–53 ms | 7,6 MiB |
| Phim, đang mở một bản nhạc | 66–79 ms | 10,2 MiB |
| Ảnh, một tấm 2560×1600 | 46–49 ms | 12,7 MiB |
| Máy | 49–59 ms | 13,0 MiB |
| PDF, một tệp sáu trang ảnh | 48–65 ms | 48,5 MiB |

- Lần mở đầu tiên sau khi bật máy hoặc sau khi cài lâu hơn, khoảng 0,3 giây.
- Để yên thì Tệp, Giấy, Ảnh, Quay không dùng CPU. Máy dùng 0,6% của **một nhân** vì nó đọc số mỗi giây.
- Quay màn hình một cửa sổ mẫu đạt 60 hình mỗi giây.
- **Chưa so với ứng dụng của Windows.** Muốn so phải mở chúng trên máy của bạn và đo cùng một cách.

## Chưa thử

Dừng hay chạy một dịch vụ thật, tìm người giữ tệp trên ổ mạng, quay cả màn hình và quay một vùng thật, micro, kéo thả bằng chuột, bộ gõ tiếng Việt, trình đọc màn hình trong ứng dụng, đổi công tắc khởi động thật, nén và giải nén từ menu, màn hình HDR, PDF có mật khẩu.

## Thay, bọc hay để yên

| Ứng dụng của Windows | Cách làm | Tình trạng |
|---|---|---|
| Explorer (cửa sổ tệp) | Thay: **Tệp** | Bản đầu xong |
| Task Manager, Services, Resource Monitor | Thay: **Máy** | Bản hai xong ở 1.10. Chưa có nhiệt độ, lịch sử nhiều ngày và danh sách kết nối |
| Notepad | Thay: **Giấy** | Bản đầu xong |
| Photos | Thay phần xem: **Ảnh** | Bản đầu xong |
| Media Player, Movies & TV | Thay: **Phim** | Bản đầu xong |
| Xem PDF bằng Edge | Thay: **PDF** | Bản đầu xong, chưa chọn được chữ |
| Snipping Tool, Game Bar | Chụp đã có trong vỏ, quay: **Quay** | Bản đầu xong |
| Calculator | Thay: **Tính**. Ô tìm của Aether cũng tính luôn | Bản đầu xong. Chưa có đồ thị và tỉ giá |
| Clock, Sticky Notes | Thay trong vỏ | Sau |
| Dọn đĩa | Thay: một trang trong Tệp, có cách ly trước khi bỏ | Sau |
| Paint, Sound Recorder | Gộp vào Ảnh và Quay | Sau |
| Cài đặt | Bọc: phần hay dùng ở trong bảng, phần còn lại mở của Windows | Đã vậy từ 0.32 |
| Trình duyệt, Store, Defender, Terminal, Registry | Để yên. Đụng vào là hại bảo mật hoặc không mang lại gì | Không làm |
