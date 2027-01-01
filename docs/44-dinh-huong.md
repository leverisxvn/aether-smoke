# Aether: định hướng từ 1.3 đến 3.0

Viết ngày 30/12/2026, khi 1.2 vừa đóng gói. Nối tiếp [kế hoạch 0.35 đến 1.0](42-ke-hoach.md). Chỗ nào là phỏng đoán thì ghi rõ. Số bản và thứ tự có thể đổi sau mỗi cổng quyết định.

> **Đổi hướng ngày 31/12/2026.** 1.8 không còn là phòng điều khiển AI mà là **Khói xếp cửa sổ**. Lý do: định vị đầu tiên của dự án là *toàn quyền quyết định không gian làm việc, giao diện và bố cục*, mà tới 1.7 Aether mới chỉ chia đều được vài cửa sổ từ một cái menu. Phần AI lùi về sau 2.0 và làm nhỏ hơn.

> **Đổi hướng lần hai, cùng ngày.** 1.9 là **Bộ ứng dụng**: Aether có ứng dụng riêng thay cho những thứ có sẵn của Windows. Bản đầu của tài liệu này ghi "không viết lại Notepad, Task Manager". Chủ dự án muốn ngược lại: thay hết, bằng Rust, nhẹ và đẹp hơn. Chi tiết và những dự án đã học nằm ở [tài liệu ứng dụng](45-ung-dung.md). Phần "Ra ngoài" nhập vào 2.0.

## Tóm tắt

**Aether là lớp vỏ có vật chất.** Mọi thứ trên màn hình nằm trong cùng một khối khói: cửa sổ rẽ khói, ứng dụng nặng làm khói đặc, AI đang chờ làm khói tụ lại. Người khác làm giao diện đẹp hơn hoặc nhẹ hơn. Aether làm giao diện mà **nhìn là biết máy đang thế nào, chạm vào là đổi được**.

Ba việc lớn, theo thứ tự:

1. **Đưa khói ra khỏi dải và bảng**, để cả cửa sổ của ứng dụng khác cũng sống trong đó (1.3 đến 1.5).
2. **Trở thành lớp vỏ dùng hằng ngày được**, cho cả người không phải bạn (1.6 đến 2.0).
3. **Mở ra** cho AI, cho người làm bầu trời riêng, và cho hệ điều hành khác (2.x đến 3.0).

## Thế trận đã đổi

| | Chuyện gì xảy ra trong 2026 | Nghĩa là gì với Aether |
|---|---|---|
| **Apple** | Liquid Glass bị chê khó đọc. macOS 27 và iOS 27 làm nền mờ mạnh hơn, thêm dải nền dưới nút khi nội dung cuộn qua, và cho người dùng **một thanh trượt** từ trong tới gần như đục | Apple để người dùng tự chọn giữa đẹp và đọc được. Ba thể của khói tự làm việc đó theo bàn tay |
| **Microsoft** | Nói Windows 11 nhanh hơn tới 20%, taskbar di chuyển được, tìm kiếm bỏ Bing. Một máy 8 GB do báo thử giảm từ 5 xuống 3,3 GB sau khi lên 26H2. Đợt tiếp theo cho người thử trong tháng 1/2027 | "Windows nặng nề" đang yếu dần. Start vẫn bị chê nhiều nhất |
| **WinRust** | Lên báo ngày 24/12: taskbar, Start, Explorer, tìm tệp, Task Manager, Cài đặt, viết bằng Rust, mã mở, hơn 12.800 sao. Tác giả tự đo 46 MB so với 366 MB | Đối thủ gần nhất, và từ 1.9 Aether vào thẳng sân này với tám ứng dụng. Họ giống Windows 11, chưa ký số, và bài báo cảnh báo bộ cài đổi dịch vụ cùng hành vi vỏ. Chỗ Aether khác: một vật liệu chung, không cần quyền quản trị, không gì mất hẳn |
| **Seelen UI** | Đẹp, nhiều người dùng, dựa trên WebView2, bị than là ngốn RAM | Chứng minh có người muốn thay vỏ Windows |

Ba kết luận:

- **"Nhẹ" không còn là chỗ đứng riêng.** Đó là vé vào cửa. Aether 0.35 dùng 30 MiB trên NVIDIA và 65 MiB trên Intel lúc nghỉ, nhưng cách đo khác WinRust nên không được đem so.
- **Chỗ chưa ai đứng là vật liệu có nghĩa.** Kính của Apple và các kiểu của WinRust đều là lớp sơn.
- **Tin cậy là điểm khác thứ hai.** Aether chạy quyền thường, không đổi dịch vụ, việc nào cũng có đường lui. Phải giữ và phải nói ra.

## Soi thẳng dự án

**Đang mạnh**

- Khói mô phỏng thật: gió, bảy lớp chiều sâu, đi vòng quanh vật thể. 5,2 ms trên Intel UHD ở 1920×1200.
- Hai tiến trình tự cứu nhau, có bài thử bấm loạn, chết giữa chừng, nâng cấp dở dang.
- Không dùng trình duyệt nhúng, không driver, không chèn mã.

**Đang yếu, xếp theo mức nghiêm trọng**

| Lỗ hổng | Bằng chứng | Vá ở |
|---|---|---|
| Chưa từng đăng nhập thật bằng Aether | Mới thử với chương trình giả đứng thay Explorer | Cần bạn, trước 1.6 |
| Trình đọc màn hình chưa thử với người dùng thật | Mới có bài thử tự động đi qua dải và bảng, từ 1.5 | 2.0 |
| Chỉ chạy trên đúng một máy | Chưa có AMD, máy yếu, 4K thật, máy cảm ứng | 2.0 |
| Hai giao diện sống chung | **Xong ở 1.6.** Thanh cũ đã gỡ, mã còn khoảng 42.500 dòng, vòng lặp chính là các hàm ngắn | 1.6 |
| Tìm tệp còn nông | **Xong ở 1.7.** Có chỉ mục tên riêng, 56.658 tên trên máy này, mỗi lần tìm 2–11 ms | 1.7 |
| Chưa có chữ ký số | SmartScreen cảnh báo trên máy khác | 2.0 |
| Chưa đo lại đầy đủ từ 0.35 | Số của 1.x chỉ là kiểm nhanh | Cần 1 đến 2 giờ cắm sạc |

## Bên trong

### 1. Khói 2.0: một vật liệu, nhiều nghĩa

Mỗi hiện tượng của khói chỉ mang **một** nghĩa, và nghĩa đó không bao giờ đổi. Đây là thứ biến hiệu ứng thành ngôn ngữ.

| Khói làm gì | Nghĩa | Tình trạng |
|---|---|---|
| Đặc lại | Nặng, nhiều RAM | Có từ 0.36 |
| Mực dâng | Cả máy sắp đầy | Có từ 1.0 |
| Tan theo gió | Đã đóng, gọi lại được | Có từ 0.36 |
| Bị hút vào vòng đèn | Nhường máy cho game | Có từ 0.35 |
| Gom thành khối | Bạn đang ở đây, chỗ này bấm được | Có từ 1.3 |
| Rẽ ra | Có vật đi qua | Có từ 1.4 |
| Dâng lên phủ kín | Bố cục đang đổi, cửa sổ sắp nằm vào ô | Có từ 1.8 |
| Một sợi khói bay lên | Có việc đang chạy ngầm | Sau 2.0 |
| Đứng yên ngưng đọng | Đang chờ bạn | Sau 2.0 |

Kỹ thuật cần làm:

- **Ba thể** (đã làm) dùng lại đúng những mẫu khói shader đã đọc. Phần tan ra là một shader riêng, nên các bảng không tốn thêm gì trên Intel.
- **Ánh sáng HDR.** Khói vốn tính bằng số thực 16 bit rồi bị ép về 8 bit khi ra màn hình. Trên màn HDR, viền sáng có thể sáng *thật*. Làm thành shader riêng để máy thường không trả giá.
- **Tốt cho OLED.** Dải tan ra khi không ai chạm thì không còn hình đứng yên suốt ngày. Đây là phỏng đoán có lý, chưa đo.

**Luật giữ đẹp**: chữ luôn đạt tương phản 7:1, mỗi hiệu ứng mới phải trả lời được "nó cho biết điều gì", và trắng, đen, xám không đổi.

### 2. Một lõi thay vì hai giao diện

Tách làm ba tầng, tầng dưới không biết tầng trên:

| Tầng | Giữ gì | Không được biết |
|---|---|---|
| **khói** | Mô phỏng, shader, vật liệu, chữ | Windows, ứng dụng, tệp |
| **sự kiện** | Một dòng dữ kiện duy nhất: cửa sổ, pin, mạng, thông báo, AI, RAM | Màn hình trông ra sao |
| **vỏ** | Dải, bảng, thao tác | Dữ kiện lấy từ đâu |

Bar cũ đã được gỡ ở 1.6. Tìm, Hôm nay, Cửa sổ, Thông báo, Điều khiển và Khay tạm có bảng khói riêng. Ba tầng chưa tách hẳn thành ba gói, nhưng nghe sự kiện, giữ dữ kiện và vẽ đã nằm ở các tệp khác nhau.

**Xong khi**: không còn vòng lặp 2.000 dòng, mã giảm ít nhất 8.000 dòng, không mất tính năng nào, RAM lúc nghỉ trên Intel không quá 50 MiB.

### 3. Ngân sách cứng

Số nào vượt thì bản đó không được ra. Hai cột cuối là mục tiêu, chưa đạt.

| | Gần nhất | 1.6 | 2.0 |
|---|---:|---:|---:|
| RAM riêng lúc nghỉ, NVIDIA | 22,7 MiB (1.6) | 28 | 25 |
| RAM riêng lúc nghỉ, Intel | 74,4 MiB (1.6), **chưa đạt** | 50 | 45 |
| RAM trong game | khoảng 8 MiB | 8 | 8 |
| GPU mỗi khung, Intel UHD | 5,2 ms | 5,2 | 4,5 |
| Khung hình trễ quá 1,5 nhịp | dưới 1% | dưới 1% | dưới 0,5% |
| Bấm tới lúc bảng bắt đầu hiện | chưa đo | 1 khung | 1 khung |
| Aether sập lúc làm shell thì có lại sau | 11 giây khi kẹt nặng nhất | 5 | 3 |
| Chạy liền không rò rỉ | chưa đo đủ lâu | 24 giờ | 7 ngày |

### 4. Ai cũng dùng được

Đây là lỗ hổng lớn nhất về chất lượng, và cũng là chỗ Liquid Glass bị chê nhiều nhất.

- Mọi ô bấm trong bảng đã có sẵn vị trí, tên và hành động. Một lớp chung biến danh sách đó thành phần tử cho trình đọc màn hình, nên **viết một lần dùng cho mọi bảng**.
- Tương phản cao: khói dừng, bảng thành khối đặc, viền rõ, dùng màu hệ thống. Đây là ngoại lệ duy nhất của luật trắng, đen, xám.
- Dùng hết được chỉ bằng bàn phím. Ô đang đứng luôn thấy rõ.
- Cỡ chữ theo thiết lập của Windows.

**Xong khi**: bật Narrator, nhắm mắt vẫn mở được ứng dụng, đổi âm lượng và đọc thông báo.

## Bên ngoài

### 5. Cửa sổ sống trong khói

Đây là khoảnh khắc lớn nhất của cả lộ trình, và là thứ không đối thủ nào ở trên có. Làm hai bước, bước sau chỉ làm nếu bước trước đẹp.

**Bước A, chỉ cần vị trí cửa sổ.** Kéo cửa sổ thì khói dạt ra, cuộn lại phía sau và để một vệt. Thả tay thì khói lắng quanh chân cửa sổ. Engine đã biết cho gió đi vòng quanh 8 vật thể, Aether đã nghe được lúc cửa sổ bắt đầu bị kéo. Cần nối hai thứ đó. Không chèn gì vào ứng dụng.

**Bước B, dùng một ảnh chụp.** Thu nhỏ hoặc thổi một cửa sổ từ dock thì chính hình của nó tan thành khói rồi chảy vào icon. Gọi lại thì khói tụ thành cửa sổ. Chỉ chụp một ảnh đúng lúc đó, không quay liên tục, không lưu.

Giới hạn phải nói trước:

- Khói nằm *sau* cửa sổ. Phóng to cửa sổ thì không thấy gì, và khi đó khói ngủ để đỡ điện.
- Không bao giờ chụp game hay ứng dụng tự chặn chụp. Những cái đó tan bằng khói trơn.
- Thu nhỏ bằng nút trên cửa sổ vẫn dùng hoạt ảnh của Windows.

### 6. Vỏ đủ việc cả ngày

Thứ tự theo số lần chạm mỗi ngày:

1. **Tìm** (đã có ở 1.7). Kế hoạch đầu là dùng chỉ mục có sẵn của Windows. Khi thử, nó trả lời trong 5–20 ms nhưng **không chứa mục nào** trong Desktop, Documents, Pictures, Music, Videos và Downloads của máy này, vì Windows chỉ lập chỉ mục những thư mục được chỉ định. Aether không tự đổi thiết lập đó. Nó có chỉ mục tên của riêng mình: một tệp khoảng 4 MB, chỉ mở khi đang tìm. Không đọc thẳng bảng tệp của ổ đĩa, vì cách đó cần quyền quản trị. Mục tiêu dưới 50 ms đã đạt.
2. **Không gian** (đã có ở 1.7 cho cửa sổ và tệp). Mỗi việc là một đám khói. Cất cả đám đi khi xong, gọi lại đúng chỗ hôm sau. Thẻ trình duyệt cần gói Sessions và chưa được thử lại trên lõi mới. AI trong một không gian là việc của bản sau.
3. **Bố cục** (đã có ở 1.8). Kéo cửa sổ chạm vào dải thì sương dâng lên và đọng thành các ô. Dải là thanh trượt chọn số ô, phần còn lại của màn hình là chỗ chọn ô. Xếp xong thì kéo được khe giữa hai cửa sổ. Chưa làm: xếp cùng lúc trên hai màn hình, nhớ bố cục riêng cho từng ứng dụng.
4. **Cài đặt hay dùng** tiếp tục nằm trong bảng. Phần ít dùng vẫn mở Cài đặt của Windows.
5. **Ứng dụng** (đã có ở 1.9). Tệp, Máy, Giấy, Ảnh, PDF, Phim, Quay và Tính. Mở từ Start, ghim được lên dải, mỗi cửa sổ là một tiến trình riêng nên cái này hỏng thì cái khác vẫn chạy.

### 7. Phòng điều khiển AI (sau 2.0, làm nhỏ hơn)

Bạn làm việc với Codex, Claude và Antigravity cùng lúc, và chưa hệ điều hành nào coi đó là việc của mình. Aether đã đọc được hạn mức và biết lúc nào AI làm xong.

- **Sợi khói cho mỗi tác nhân.** Đang làm thì bay lên, chờ bạn thì ngưng đọng ở đảo, xong thì tan. Không cần mở từng cửa sổ để xem.
- **Cổng nói chuyện.** Một lệnh nhỏ `aether` để công cụ tự báo trạng thái thay vì Aether phải đoán từ nhật ký. Chỉ nhận từ tài khoản đang đăng nhập, chỉ trên máy này.
- **Dự báo hạn mức**: "với nhịp này thì còn đủ tới 17 giờ", và gợi ý tài khoản còn nhiều nhất.
- **AI sắp xếp giúp, bạn bấm đồng ý.** AI được *đề nghị* mở, xếp hoặc cất một không gian. Aether hiện đề nghị và không bao giờ tự làm. Chữ do AI gửi chỉ là chữ, không phải lệnh.
- Không đọc nội dung trò chuyện, không gửi gì ra mạng, không giữ khóa đăng nhập.

### 8. Ra khỏi chiếc máy này

**Chữ ký số.** Mình từng ghi là phải mua chứng chỉ. Tra lại thì có bốn đường, và đường rẻ nhất của Microsoft không dùng được:

| Đường | Giá | Có hợp không |
|---|---|---|
| Azure Artifact Signing | khoảng 10 USD một tháng | **Không.** Cá nhân chỉ được ở Mỹ và Canada |
| SignPath Foundation | Miễn phí | Chỉ cho dự án **mã mở** đủ điều kiện |
| Microsoft Store, gói MSIX | Miễn phí, Microsoft ký lại | Có thể cho một bản chạy cạnh Explorer. Chưa rõ gói này có được phép làm vỏ đăng nhập không |
| Chứng chỉ OV | 150 đến 300 USD một năm | Được ở mọi nước. SmartScreen vẫn cảnh báo cho tới khi đủ uy tín |

Chứng chỉ EV đắt hơn và từ 2024 không còn giúp qua SmartScreen ngay, nên bỏ.

**Mở mã hay không** là quyết định lớn nhất của bạn. Mình nghiêng về **mở, giấy phép GPL**, sau khi dọn xong lõi ở 1.6. Một lớp vỏ thấy mọi thứ trên màn hình thì người ta cần xem được mã để tin, và có cơ hội được ký miễn phí. GPL cho người khác học và góp, nhưng ai phát hành bản sửa cũng phải mở mã theo. Cái giá: khói có thể bị học theo, và gần như không quay lại được.

**Trước khi người lạ dùng** (2.0): trang giới thiệu với phim thật, tự kiểm tra bản mới, gửi báo lỗi chỉ khi người dùng bấm, thử trên ít nhất 5 máy khác nhau, và kiểm tra tên "Aether" có vướng nhãn hiệu không.

## Lộ trình

| Bản | Khoảnh khắc | Bên trong | Ra được khi |
|---|---|---|---|
| **1.3 Ba thể** (đã có) | Tay tới gần, dải tụ lại từ khói | Mật độ theo khoảng cách | Chữ đạt 7:1 ở mọi thể. GPU trên Intel tăng không quá 3% |
| **1.4 Khói sống** (đã có) | Mở lên là trời bừng sáng. Kéo mặt trời đi, kéo cửa sổ thì khói cuộn theo. Thêm hố đen | Cửa sổ thành vật thể, shader riêng cho cảnh hiếm | Bốn bầu trời cũ không tốn thêm trên Intel |
| **1.5 Ai cũng chạm được** (đã có) | Kéo lên từ dải, bảng tụ lại theo tay | Trình đọc màn hình, tương phản cao, chạm và bút | Dùng được chỉ bằng Narrator hoặc chỉ bằng bàn phím |
| **1.6 Một lõi** (đã có, còn nợ RAM trên Intel và lần đăng nhập thật) | Khay, Không gian, một ô tìm cho tất cả | Gỡ Bar cũ, tinh giản RAM | Đạt ngân sách. Đã đăng nhập thật |
| **1.7 Tìm và không gian** (đã có) | Thổi cả một buổi làm việc đi, sáng mai gọi lại | Chỉ mục, lưu và phục hồi không gian | Kết quả đầu dưới 50 ms. 20 lần cất và gọi không mất gì |
| **1.8 Khói xếp cửa sổ** (đã có) | Kéo cửa sổ chạm dải, sương dâng lên và đọng thành các ô. Thả tay thì mọi cửa sổ hiện ra đúng chỗ | Mười bố cục, khe kéo được, nhớ và hoàn tác | Không cửa sổ nào đè lên nhau, kể cả cửa sổ không chịu nhỏ lại |
| **1.9 Bộ ứng dụng** (đã có) | Dải dưới không còn biểu tượng nào của Windows ngoài Terminal | Tám ứng dụng trong một tệp 3,4 MB, tự vẽ bằng CPU | Mỗi ứng dụng hiện dưới 100 ms, nghỉ thì gần như không tốn gì |
| **1.10 Máy tận gốc** (đã có) | *Ai đang giữ tệp này?* có câu trả lời ngay, kèm nút đóng | Đĩa và mạng thật của từng ứng dụng, trang dịch vụ, hỏi thẳng ổ đĩa và card mạng | Không cần quyền quản trị, không driver. Tổng mạng và đĩa nhanh hơn bảy lần |
| **2.0 Vỏ hằng ngày** | Đăng nhập là vào thẳng khói. Người lạ cài xong trong một phút | Chữ ký, tự cập nhật, báo lỗi. Chỉ sửa, không thêm | Bạn dùng 30 ngày liền không phải về Explorer. 5 máy, có AMD và máy yếu |
| **2.x AI trong khói** | Một sợi khói cho mỗi AI đang làm, ngưng lại khi nó chờ bạn | Lệnh `aether`, chỉ nhận trên máy này | Biết AI nào chờ mà không mở cửa sổ |
| **2.x Bầu trời mở** | Bầu trời do người khác làm | Định dạng bầu trời, bảng nhỏ khai báo bằng dữ liệu, HDR, máy ARM | Bảng của người khác không thể làm sập Aether |
| **3.0 Rời Windows** | Cùng khối khói đó, trên Linux | Tầng khói chạy bằng Vulkan | Xem cổng số 4 |

Mỗi bản vẫn chỉ qua bộ kiểm nhanh vài phút. Đo đầy đủ ở 1.6 và 2.0.

## Bốn cổng quyết định

Tới mỗi cổng thì dừng lại, nhìn số rồi mới đi tiếp.

1. **Sau 1.3: dải tan ra có đẹp hay khó tìm?** Nếu bạn phải đi tìm dải thì chỉ giữ thể sương và khối.
2. **Sau 1.4: khói rẽ có đáng tiền điện không?** Hiện nó chỉ chạy lúc kéo và 3,5 giây sau đó. Nếu đo đầy đủ thấy tốn hơn 15% điện của Aether thì thêm công tắc.
3. **Sau lần đăng nhập thật: bỏ hẳn Explorer hay để nó chạy ẩn?** Hỏng nhiều thì để chạy ẩn, mất khoảng 90 MiB mà người dùng không thấy khác.
4. **Trước 3.0: có ai cần không?** Linux chỉ làm nếu 2.0 có người dùng thật. Đi đường đó là bỏ Vanguard, FACEIT và nhiều ứng dụng Windows, nên nó là nhánh thứ hai, không thay bản Windows.

## Không làm

- Driver, chèn mã vào ứng dụng khác, tắt bảo mật hay Windows Update.
- "Dọn RAM" bằng cách ép ứng dụng nhả bộ nhớ.
- Viết lại trình duyệt, Store, Defender hay Registry. Đụng vào là hại bảo mật hoặc không mang lại gì.
- Tự giành quyền mở tệp. Bấm đúp vẫn mở ứng dụng cũ cho tới khi người dùng tự chọn Aether.
- Kho tiện ích chạy mã lạ ngay trong Aether.
- Quảng cáo, tài khoản bắt buộc, thu thập dữ liệu ngầm.
- Màu nhấn. Khói không có màu, ánh sáng đi qua nó mới có.

## Rủi ro lớn nhất

| Rủi ro | Cách giữ |
|---|---|
| Làm quá nhiều, không gì chín | Mỗi bản một khoảnh khắc. 1.6 và 2.0 cấm thêm tính năng |
| Windows đổi làm hỏng chỗ dựa | Chỉ dùng cửa chính thức. Hỏng thì tự lui về Explorer |
| Chống gian lận hiểu lầm | Không đụng tiến trình game, kể cả chụp ảnh cửa sổ |
| Đẹp trên máy này, chậm trên máy khác | 2.0 không ra nếu chưa thử 5 máy |
| Chỉ một người dùng thử | Từ 1.6 cần thêm 3 đến 5 người bạn dùng hằng ngày |

## Cần bạn quyết

1. **Mở mã hay giữ kín?** Cần câu trả lời trước 1.6, vì nó đổi cách dọn mã và đường lấy chữ ký.
2. **Khi nào đăng nhập thử?** Khoảng 30 phút, trên một tài khoản Windows riêng, theo [hướng dẫn này](43-dang-nhap.md).
3. **Có máy nào mượn được không?** Ưu tiên máy đồ họa AMD, rồi tới máy yếu 8 GB, rồi máy cảm ứng.

## Nguồn

Đọc ngày 30/12/2026. Số của Microsoft và WinRust do chính họ công bố, mình chưa kiểm lại.

- [WinRust, bài của Wccftech](https://wccftech.com/developer-rebuilds-windows-shell-in-rust-slashing-ram-usage-by-87-and-delivering-up-to-185x-faster-file-searches/). Bài này cũng chỉ ra phép so tìm kiếm 185 lần dùng cách quét thư mục bằng lệnh, không phải tìm kiếm có chỉ mục của Windows.
- [Microsoft nói về 2026 và 2027, Windows Latest](https://www.windowslatest.com/2026/12/25/were-not-done-microsoft-says-windows-11-got-20-faster-in-2026-and-2027-could-bring-a-free-ssd-speed-boost-and-more-ram-savings/)
- [Bảng điểm sáu tháng của Windows 11, PCWorld](https://www.pcworld.com/article/3246761/microsoft-promised-a-better-windows-11-heres-its-6-month-report-card.html)
- [iOS 27 sửa Liquid Glass, 9to5Mac](https://9to5mac.com/2026/06/12/ios-27-fixes-liquid-glass-and-not-just-with-a-slider/) và [đánh giá macOS 27, MacStories](https://www.macstories.net/stories/macos-27-the-macstories-review/2/)
- [Seelen UI và chuyện RAM, Windows News](https://windowsnews.ai/article/seleen-ui-a-free-windows-11-shell-overhaul-with-dock-tiling-and-ram-caveats.381969), mới đọc qua phần tóm tắt tìm kiếm
- [Các đường ký ứng dụng](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) và [điều kiện của Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart), Microsoft Learn
