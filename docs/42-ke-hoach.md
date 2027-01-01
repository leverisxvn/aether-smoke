# Kế hoạch từ 0.35 đến 1.0

Viết ngày 30/12/2026, sau bản 0.34. Phần mã của 0.35 đến 1.2 đã xong. Từ 1.3 trở đi, đọc [định hướng đến 3.0](44-dinh-huong.md).

## Hướng đi

Aether bắt đầu là giao diện. Từ 0.35 nó có thêm việc thứ hai: **quản sức máy**. Hai việc dùng chung một ý: khói cho thấy máy đang nặng ở đâu, và thổi khói đi thì máy nhẹ thật.

> Liquid Glass và Solid là vật liệu để nhìn. Khói của Aether là vật liệu có việc để làm.

## Máy đang nặng ở đâu

Đo một lần khi máy đang được dùng, bật được 2 giờ. Windows 11 Home 26H2, RAM 15,6 GiB. Số của từng nhóm là bộ nhớ riêng đang nằm trong RAM.

| Nhóm | RAM |
|---|---:|
| Chrome, 23 tiến trình | 2.720 MiB |
| Ứng dụng AI: ChatGPT, Claude, Codex | khoảng 1.640 MiB |
| Defender | 311 MiB |
| 51 tiến trình dịch vụ của Windows (svchost) | 174 MiB |
| WebView2 | 141 MiB |
| **Vỏ Windows: Explorer, Start, tìm kiếm** | **khoảng 130 MiB** |
| Toàn máy đang dùng | 11,1 GiB |

Aether 0.34 lúc nghỉ dùng 30 MiB khi vẽ bằng NVIDIA và 75 MiB khi vẽ bằng Intel.

Ba điều rút ra:

1. **Bỏ Explorer chỉ bớt được nhiều nhất khoảng 130 MiB**, chưa trừ phần của Aether. Nên làm vì trải nghiệm và quyền kiểm soát, không phải vì RAM.
2. **Phần nặng nhất là ứng dụng chạy nền.** Quản tốt Chrome và nhóm AI có thể được nhiều hơn mọi mẹo chỉnh Windows cộng lại.
3. **Khoảng 5,5 GiB chưa rõ của ai.** Tổng bộ nhớ riêng chỉ là 5,6 GiB. Phần còn lại gồm bộ nhớ dùng chung, nhân, trình điều khiển và đồ họa. Phải tách được phần này trước khi hứa con số nào.

## Ranh giới

- **Không viết driver, không chèn mã vào chương trình khác.** Máy có Riot Vanguard và FACEIT tự chạy. Hai phần mềm chống gian lận này có thể coi việc đó là gian lận, và tài khoản game có thể bị khóa.
- **Không tắt Defender, tường lửa, UAC hay Windows Update** để lấy số đẹp.
- **Không "dọn RAM" bằng cách ép ứng dụng nhả bộ nhớ.** Số giảm ngay nhưng ứng dụng phải đọc lại từ đĩa, nên máy giật hơn.
- **Mỗi thay đổi phải có số trước, số sau và nút hoàn tác.** Không đo được lợi ích thì bỏ.
- **Aether chạy bằng quyền thường.** Việc cần quyền quản trị nằm trong một chương trình nhỏ riêng, chỉ mở khi bạn bấm rồi thoát ngay.
- Không cắt độ đẹp để đổi lấy số.

## Các bản

### 0.35 · Cân (đã xong)

Đạt mọi mục tiêu trừ RAM trên Intel: 65 MiB lúc nghỉ, chưa xuống dưới 50. Chưa thử với game thật.

Biết chính xác máy nặng ở đâu, và Aether biến mất khi bạn chơi game.

- **Sổ cân**: ghi RAM, CPU, GPU và số tiến trình ở cùng một thời điểm sau khi đăng nhập, gom theo ứng dụng thay vì theo tiến trình. Đây là mốc cho mọi bản sau.
- **Chế độ game**: khi một ứng dụng chiếm toàn màn hình, Aether trả hết tài nguyên đồ họa. Thoát game thì khói tụ lại.
- **Giảm RAM trên Intel**, nơi 0.34 còn cách mục tiêu xa nhất.
- *Phần nhìn*: vào game, khói bị hút về một điểm rồi tắt. Thoát ra, nó thở trở lại.

**Xong khi**: trong game Aether dùng 0% GPU và không quá 15 MiB. Lúc nghỉ không quá 30 MiB trên NVIDIA và 50 MiB trên Intel. Khung hình của game không đổi khi có hoặc không có Aether.

### 0.36 · Thổi (đã xong)

Làm xong mây theo RAM, thổi đi, gọi lại và nhường chỗ. Phiên Chrome dùng tính năng mở lại thẻ của chính trình duyệt. Số RAM và điện trong một buổi làm việc thật còn chờ đo ở 1.0.

Quản ứng dụng nền, phần có lợi nhất.

- **Khói nặng theo RAM**: ứng dụng càng nặng, khói quanh icon của nó trong dock càng đặc. Không thêm số, không thêm màu.
- **Thổi đi**: quét tay qua ứng dụng nặng thì Aether yêu cầu nó đóng đúng cách và nhớ để mở lại. Tài liệu chưa lưu thì ứng dụng vẫn hỏi như thường.
- **Cất phiên Chrome**: nối phần Sessions đã có vào nút này. Lưu tab, đóng cửa sổ, bấm một lần để mở lại.
- **Nhường chỗ**: ứng dụng bị che lâu được chuyển sang mức tiết kiệm CPU và được Windows thu hồi RAM trước. Đưa lên trước thì trở lại ngay.
- **Không đụng tới**: nhạc, cuộc gọi, tải xuống, game, UniKey và công cụ AI đang làm việc.

**Xong khi**: có số RAM và điện trước và sau trong một buổi làm việc thật, và không ứng dụng nào mất dữ liệu.

### 0.37 · Dọn nền (đã xong)

Làm xong danh sách khởi động, sổ hoàn tác và trang dịch vụ (chỉ xem, vì đổi dịch vụ cần quyền quản trị). Phần nhìn "trời trong lên theo phần vừa dọn" làm xong ở 1.0. Chưa thử với một lần đăng nhập thật.

Chỉnh Windows sâu hơn, từng món một.

- **Khởi động cùng máy**: bạn đã tắt nhiều. Còn bật, ngoài phần bảo mật và chống gian lận: Grass, Sideloadly, OneDrive, EA, Epic, Prism, Cloudflare WARP, HotLingo, FxSound, ch-relay, RustWTM và UniKey. Aether hiện danh sách, bạn chọn.
- **Dịch vụ có thể xét**: Bonjour, UltraViewer, bộ in (không thấy máy in thật nào), WSL và lập chỉ mục tìm kiếm. Mỗi món ghi rõ tắt đi thì mất gì.
- **Tiến trình ngầm của Windows**: tiện ích, gợi ý, ứng dụng chạy nền, chỉ qua các cài đặt mà Windows cho phép.
- **Sổ hoàn tác**: ghi giá trị cũ trước khi đổi. Một nút trả tất cả về như trước.
- *Phần nhìn*: dọn xong, trời trong lên đúng theo phần vừa giải phóng.

**Kỳ vọng thật**: toàn bộ svchost chỉ 174 MiB, nên phần dịch vụ được vài chục MB. Lợi chính là ít việc chạy ngầm hơn và đăng nhập nhanh hơn.

**Xong khi**: mọi thay đổi hoàn tác được, kiểm tra trên máy ảo hoặc tài khoản thử trước khi dùng trên tài khoản chính.

### 0.38 · Không Explorer (phần mã đã xong, chờ đăng nhập thử)

Aether đã biết làm shell của một tài khoản và lui về Explorer khi lỗi. Đã thử với một chương trình giả đứng thay Explorer. Câu hỏi bên dưới vẫn chờ [một lần đăng nhập thật](43-dang-nhap.md).

Đăng nhập là vào thẳng khói. Đây là lúc Aether trở thành shell thật.

- Làm trên **một tài khoản Windows riêng để thử**. Tài khoản chính giữ nguyên.
- Đặt Aether làm shell cho riêng tài khoản đó. `--login` đã có nhưng chưa từng thử với đăng nhập thật. Tính năng Shell Launcher chính thức không có trên bản Home.
- **Câu hỏi phải trả lời trước tiên**: không có Explorer thì ứng dụng Store, Cài đặt, thông báo, khay hệ thống, các phím Win và mục tự khởi động còn chạy đến đâu? Mình dự đoán nhiều thứ sẽ hỏng. Phải thử mới biết mức độ.
- **Đường lui**: Aether lỗi hai lần liên tiếp thì Explorer tự mở và shell cũ được đặt lại. Ctrl+Shift+Esc luôn dùng được.

**Điểm quyết định**: nếu phần hỏng quá nhiều, giữ Explorer chạy ẩn bên dưới. Người dùng không thấy khác biệt và chỉ mất khoảng 90 MiB.

### 0.39 · Lấp chỗ trống (đã xong phần mã)

Làm xong khay hệ thống riêng, các phím Win, phím âm lượng và phím nhạc khi không có Explorer. Mục tự khởi động đã có từ 0.38.

- Khay đã thử với một chương trình thật. Phím Win mới kiểm bằng test, chưa thử với bàn phím thật.
- **Không làm**: mở thư mục mặc định bằng bảng Tệp. Bảng này để tìm và mở nhanh, chưa thay được Explorer khi chép và kéo nhiều tệp.
- Vẫn chờ [một lần đăng nhập thật](43-dang-nhap.md) trước khi đưa sang tài khoản chính.

### 1.0 · Hoàn thiện (đã xong phần mã)

Làm xong mực khói theo RAM, khói đóng mở mịn hơn, bảng chào, bản tĩnh cho máy không có GPU phù hợp, nhật ký lỗi. Bố cục đã dựng thử ở sáu cỡ màn hình.

**Còn thiếu, và cần bạn**:

- Một lần [đăng nhập thật](43-dang-nhap.md) trên tài khoản thử.
- Chữ ký số cho bộ cài. Phải mua chứng chỉ mang tên bạn, mình không làm thay được.
- Máy khác để thử: đồ họa AMD, máy yếu, màn hình 4K thật.
- Bộ đo đầy đủ, khoảng một đến hai giờ, máy cắm sạc và không ai dùng.

### Sau 1.0

| Bản | Nội dung | Vì sao |
|---|---|---|
| 1.1 · đã xong | Tệp làm được việc hằng ngày ngay trong bảng: chọn nhiều, chép, chuyển, đổi tên, xóa vào thùng rác, hoàn tác | Trước đó phải mở Bar cũ hoặc Explorer |
| 1.2 · đã xong | Tiếng Anh, chọn ngôn ngữ theo Windows | Người khác mới dùng được |
| 1.3 · đã xong | Ba thể khói, sương, khối đặc nối liền nhau theo khoảng cách của tay | Điểm khác biệt rõ nhất với Liquid Glass |
| 1.4 · đã xong | Khói sống: bừng sáng lúc mở, bầu trời hố đen, kéo được ánh sáng, cửa sổ rẽ khói | Lần nhìn đầu tiên phải làm người ta dừng lại |
| 1.5 · đã xong | Kéo bảng ra khỏi dải bằng tay. Trình đọc màn hình, bàn phím, tương phản cao, cỡ chữ, chạm | Ai cũng dùng được |
| 1.6 · đã xong | Một lõi: gỡ thanh Bar cũ và Aether Lite. Bảng Khay, bảng Không gian, một ô tìm cho tất cả | Nhẹ hơn, ít chỗ hỏng hơn |
| 1.7 · đã xong | Cửa sổ tan thành khói mang hình của nó và đọng lại đúng chỗ. Cất, gọi lại cả không gian. Tìm tệp có chỉ mục | Hết một buổi làm việc là một lần bấm |
| 1.8 · đã xong | Khói xếp cửa sổ: kéo vào dải để chọn bố cục, thả vào ô, kéo khe để đổi cỡ | Aether quyết định bố cục màn hình, đúng định vị ban đầu |

## Đấu với Liquid Glass và Solid

| | Kính, khối | Khói của Aether |
|---|---|---|
| Bản chất | Bẻ cong thứ phía sau | Có khối lượng, gió và trí nhớ |
| Trạng thái | Một vật liệu | Ba thể: **khói** khi rảnh, **sương** khi tay tới gần, **khối đặc** khi cần đọc |
| Thông tin | Trang trí quanh nội dung | Độ đặc cho biết ứng dụng nặng hay nhẹ |
| Thao tác | Bấm, kéo | Thêm một động từ mới: **thổi** |

Quy tắc cho mỗi bản: **một khoảnh khắc khiến người xem phải thốt lên, và nó phải gắn với một việc có ích.** Vẫn trắng, đen, xám, vẫn một dải ở đáy, chữ luôn nằm trên khối đặc để đọc rõ.

## Có lật đổ được Windows không

Không, nếu Aether vẫn chạy trên Windows: nhân, trình điều khiển và bộ ghép cửa sổ vẫn là của Microsoft. Điều làm được là **thay toàn bộ phần bạn nhìn thấy, chạm vào, và quyết định thứ gì được chạy**.

Muốn đi xa hơn phải có hệ điều hành riêng, ví dụ dựng trên Linux. Khi đó sẽ mất Vanguard, FACEIT và nhiều ứng dụng Windows đang dùng. Đường này nằm ở cuối [định hướng](44-dinh-huong.md), sau 2.0 và chỉ khi có người cần.

## Bắt đầu từ đâu

**0.35.** Không có mốc đo thì mọi con số sau này đều là đoán. Bản này cũng không đổi gì trong Windows, nên rủi ro thấp nhất. Mỗi bản chỉ qua bộ kiểm nhanh vài phút. Bộ đo đầy đủ chạy một lần ở 1.0.
