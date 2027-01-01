# Aether Smoke 1.10 · Khói ngưng tụ

Trong bản này, giao diện không còn nằm trên khói. **Nó là khói.** Tấm nền, dock, nhãn, chữ số đồng hồ, Start và khay đều là những vùng đặc hơn của cùng một khối khói đang chuyển động.

Mọi thứ nằm trong **một dải ở đáy màn hình**, trên lớp sương đá lạnh. Bấm một viên thuốc thì bảng của nó tụ lại ngay phía trên, sương tràn qua mép rồi đổ xuống sàn. Mỗi lúc chỉ có một bảng mở và phần còn lại của màn hình để trống.

## Mới trong 1.10: Máy hỏi thẳng tận gốc

App **Máy** lấy số ở nơi gần gốc nhất mà Windows cho, và biết thêm ba việc: đĩa và mạng thật của từng ứng dụng, dịch vụ chạy ngầm, ứng dụng nào đang giữ tệp của bạn. Vẫn không cần quyền quản trị, không driver.

![Máy với đĩa và mạng của từng ứng dụng, dữ liệu mẫu](../results/os1100/app-tasks.png)

### Đĩa và mạng của từng ứng dụng

- **Đĩa** giờ là số byte thật sự ra vào ổ. Trước đây cột này cộng mọi thứ ứng dụng đọc ghi, kể cả những gì không hề chạm tới ổ. Windows cũ hơn 11 24H2 không cho số này, khi đó cột giữ tên *Đọc ghi* như trước.
- **Mạng** là cột mới. Windows cho biết số byte của những tiến trình thuộc về bạn. Tiến trình của hệ thống không cho, và hiện một ổ khóa nhỏ thay vì số 0. Game cũng vậy, vì Aether không động vào game.
- Đĩa và mạng có hai thẻ riêng với hai đồ thị riêng.

### Dịch vụ

![Trang Dịch vụ, dữ liệu mẫu](../results/os1100/app-tasks-services.png)

Mỗi dịch vụ có tên, việc nó làm, cách nó khởi động và RAM nó dùng. Lọc theo *Đang chạy* hoặc *Ngoài Microsoft*, tìm được cả trong phần mô tả. Chuột phải để xem tiến trình của nó. Phần lớn dịch vụ thuộc về cả máy, nên muốn dừng hay chạy thì Windows đòi quyền quản trị, và menu nói rõ điều đó. Dịch vụ bảo vệ máy và chống gian lận trong game thì không dừng được từ đây.

### Ai đang giữ tệp này?

![Trang Đang giữ, dữ liệu mẫu](../results/os1100/app-tasks-held.png)

Khi Windows không cho xóa hay đổi tên, thả tệp hoặc cả thư mục vào trang **Đang giữ**. Bạn thấy ứng dụng nào đang mở, mở đúng tệp nào, và nhờ nó đóng ngay tại đó. Trong **Tệp**, bấm chuột phải rồi chọn *Ai đang giữ?*. Khi một lần xóa hay chuyển không xong, Tệp tự nói tên ứng dụng đang giữ.

### Nhanh hơn

| Hỏi gì | Trước | Giờ |
|---|---:|---:|
| Tổng mạng và đĩa | 1,07 ms | 0,145 ms |
| Danh sách ứng dụng hiện ra khi mở Máy | chờ bộ đếm đồ họa mở xong, 125–155 ms | hiện trước, đồ họa thêm vào sau |

Bảng hiệu năng của vỏ dùng chung phần này. GPU từng ứng dụng vẫn hỏi qua bộ đếm của Windows: một câu cho mọi tiến trình mất 0,7 ms, còn hỏi thẳng driver thì phải hỏi hàng trăm câu.

## Mới trong 1.9: Bộ ứng dụng

Aether có tám ứng dụng riêng, thay cho những thứ có sẵn của Windows. Tất cả nằm trong một tệp 3,4 MB, mỗi cửa sổ là một tiến trình riêng, và cùng một thứ khói với dải và bảng.

![Tám ứng dụng của Aether, dữ liệu mẫu](../results/os190/apps.png)

| Ứng dụng | Thay cho | Làm được gì |
|---|---|---|
| **Tệp** | Explorer | Xem dạng dòng hoặc ô, khung xem trước, cân xem thư mục nào nặng, tìm trong mọi thư mục con, nén và giải nén. Xóa là vào thùng rác, Ctrl+Z lấy lại |
| **Máy** | Task Manager | Gom tiến trình theo ứng dụng, đồ thị CPU, RAM, GPU, mạng và đĩa, trang chọn ứng dụng khởi động cùng máy. Đóng nhẹ nhàng trước, buộc dừng sau |
| **Giấy** | Notepad | Nhiều thẻ, tìm và thay, giữ đúng bảng mã và kiểu xuống dòng của tệp. Bản nháp tự lưu, tắt đột ngột vẫn còn chữ |
| **Ảnh** | Photos | Mở cả thư mục, phóng to, xoay, trình chiếu, xem thông tin ảnh |
| **PDF** | Edge | Đọc, nhảy trang, phóng to, đọc ban đêm |
| **Phim** | Media Player | Phim và nhạc, phụ đề, tốc độ, cửa sổ nhỏ luôn ở trên |
| **Quay** | Snipping Tool, Game Bar | Cả màn hình, một cửa sổ hoặc một vùng, 60 hình mỗi giây, tiếng máy và micro tùy chọn |
| **Tính** | Calculator | Tính như viết tay, đổi đơn vị, dòng dưới dùng được đáp số dòng trên |

Mở từ **Start**: gõ tên, hoặc gõ thứ bạn quen gọi như `notepad`, `task manager`, `calculator`. Bấm chuột phải trên dải để ghim. Với người dùng mới, dải có sẵn Giấy, Máy, Quay và Tính. Dải bạn đã tự ghim thì giữ nguyên.

**Bấm đúp một tệp vẫn mở ứng dụng cũ.** Aether không tự giành quyền mở tệp. Muốn đổi thì dùng *Mở bằng* của Windows.

### Tính như viết tay

![Cửa sổ Tính](../results/os190/app-sum.png)

- `200 + 10%` là 220. `15% của 2 tỷ`, `500k x 3`, `2,5tr / 4` đều hiểu.
- `5 ft 10 in sang cm`, `3 chỉ sang g`, `2 tạ + 5 yến`, `100 Mbps * 8 s to MB`. Khi đáp số có đơn vị, hàng nút nhỏ hiện các đơn vị đổi được.
- Đặt tên cho một dòng, ví dụ `tiền nhà = 6tr`, rồi dùng tên đó ở dưới. `tổng` cộng mọi dòng phía trên. Sửa một dòng thì các dòng dựa vào nó đổi theo.
- `1/3 × 3` ra đúng 1. Dấu **≈** chỉ hiện khi số đã bị làm tròn.
- Ô tìm của Start dùng chung bộ tính này.

### Sửa trong vỏ

- **Bảng mở ra liền một mạch.** Trước đây khói tụ xong thì bảng đậm thêm một nấc nữa, nhìn như giật màu.
- Hình xem trước của cửa sổ không còn lộ ra sau chữ của menu.
- `200.000` trong ô tìm được hiểu là hai trăm nghìn. Trước đây nó bị đọc thành 200.
- Khi không có Aether Desktop đang chạy, mở một thư mục bằng Aether chỉ mở cửa sổ Tệp, không khởi động cả vỏ.

## Mới trong 1.8: Khói xếp cửa sổ

Từ bản này, Aether quyết định bố cục của cả màn hình. Bạn chỉ cần kéo một cửa sổ chạm vào dải dưới.

### Kéo vào dải, chọn, thả

![Sương phủ màn hình, ba ô kính khói, cửa sổ đang cầm trên tay](../results/os180/scene-weave.png)

1. **Kéo một cửa sổ chạm vào dải.** Sương lạnh dâng lên từ dải và phủ kín màn hình. Các ô kính khói đọng lại trong đó, mỗi ô mang biểu tượng của cửa sổ sẽ nằm ở đấy.
2. **Trượt tay dọc dải để đổi bố cục**: càng sang phải càng nhiều ô, từ một cửa sổ ở giữa đến sáu ô.
3. **Nhấc tay lên để chọn ô.** Ô dưới tay sáng viền, các cửa sổ khác tự nhường chỗ.
4. **Thả tay.** Mọi cửa sổ nằm đúng chỗ ngay dưới lớp sương, rồi khói bị hút về nơi bạn vừa thả và để lộ chúng ra.

![Khói bị hút về chỗ tay vừa thả](../results/os180/scene-melt.png)

Đưa tay ngang qua dải, hoặc kéo cửa sổ sang màn hình khác, thì không có gì được xếp. Nhấn **Esc** khi đang kéo thì mọi thứ ở nguyên chỗ cũ.

### Kéo khe giữa hai cửa sổ

Sau khi xếp, kéo cạnh của một cửa sổ thì **các cửa sổ kế bên đổi cỡ theo ngay lúc đang kéo**, không cái nào đè lên cái nào. Aether nhớ chỗ khe bạn vừa đặt cho lần xếp sau.

Cửa sổ nào không chịu thu nhỏ như ô của nó thì được chừa thêm chỗ, các ô khác nhường.

### Mười bố cục, hoàn tác ngay trên dải

![Hàng bố cục nhỏ ở cuối bảng Không gian](../results/os180/scene-desks.png)

- Bảng **Không gian** có một hàng màn hình thu nhỏ. Bấm vào một cái là các cửa sổ phía trước, hoặc những cái bạn đã chọn, được xếp như vậy.
- Xếp xong, dải sáng nút **Hoàn tác** trong 9 giây. Bấm là mọi cửa sổ về đúng chỗ và cỡ cũ. Mỗi lần kéo khe cũng hoàn tác được riêng.
- Tắt hiệu ứng, khói tĩnh, tương phản cao hoặc đang chơi game thì cửa sổ đi thẳng vào ô, không có sương.
- Aether không chèn gì vào ứng dụng khác. Nó chỉ nhờ Windows đặt cửa sổ vào chỗ mới.

## Mới trong 1.7: Tìm và không gian

### Cửa sổ tan thành khói

![Bốn cửa sổ rách thành dải khói và bị hút vào dải dưới](../results/os170/scene-flight.png)

Khi bạn cất một không gian, hiện màn hình nền hay thổi một ứng dụng, cửa sổ **rách ra thành từng dải khói mang chính hình của nó**. Gió trong phòng cuốn các dải đi, rồi chúng bị hút xoáy vào dải dưới. Không có gì bị thu nhỏ, trượt hay cắt.

Khi gọi lại, **mỗi cửa sổ có một luồng khói riêng** bay từ dải lên đúng chỗ của nó và đọng thành một khối băng đen có biểu tượng. Cửa sổ thật hiện ra từ trong khối đó, lần lượt từng cái.

![Khói bay lên, đọng thành chỗ của từng cửa sổ](../results/os170/scene-gather.png)

- Cửa sổ rời màn hình sau khoảng 0,04 giây. Khói chỉ phủ bên trên, không bắt bạn chờ.
- Hình cửa sổ chỉ nằm trong bộ nhớ trong lúc khói còn bay và không bao giờ được ghi ra đĩa. Trò chơi, cửa sổ cấm chụp và chế độ riêng tư chỉ có khói trơn.
- Tắt hiệu ứng, khói tĩnh, tương phản cao hoặc đang chơi game thì cửa sổ đi thẳng, không có khói.

### Cất cả một buổi làm việc

![Không gian đang mở sáng lên](../results/os170/scene-desks.png)

- Bấm vào một không gian đang mở là **cất** hết cửa sổ của nó. Bấm lần nữa là **gọi về** đúng chỗ cũ. Cất không đóng gì cả.
- Trong menu của không gian có **Cất và đóng để trả RAM**. Aether chỉ đóng những ứng dụng chắc chắn mở lại được. Cửa sổ lệnh, trò chơi, trình duyệt và ứng dụng có nhiều cửa sổ thì chỉ được cất.
- Chỗ của từng cửa sổ được nhớ cả khi tắt máy, theo đúng lần cất cuối.
- Một không gian giữ được **12 cửa sổ**, trước là 6. Có nút **chọn tất cả**.

### Tìm tệp có chỉ mục

Ô tìm giờ biết tệp nằm sâu ở mọi thư mục của bạn, kể cả ổ khác. Trên máy này 56.658 tên được lập trong 1,3 giây, và mỗi lần tìm mất **2 đến 11 ms**.

- Chỉ mục chỉ có tên, thư mục và ngày. Nội dung tệp không được đọc, và không có gì rời khỏi máy.
- Nó là một tệp khoảng 4 MB cạnh hồ sơ của Aether, chỉ được mở trong lúc bạn tìm. Lúc nghỉ không tốn RAM. Gỡ Aether là nó bị xóa.
- Thư mục của Windows và của chương trình bị bỏ qua, để kết quả chỉ có đồ của bạn.
- Các bộ lọc `type:` `in:` `age:` `ext:` vẫn dùng như trước.

### Sửa lỗi

- Nhãn nhỏ trên dải có câu dài bị mất chữ cái đầu. Giờ chữ nằm đúng giữa.

## Mới trong 1.6: Một lõi

Trước bản này Aether có hai giao diện sống chung: lớp khói mới và thanh Bar cũ nằm bên dưới. Giờ **chỉ còn một**. Mã nguồn giảm từ khoảng 56.800 xuống 42.500 dòng, chương trình chính từ 6,0 xuống 5,0 MB. Những việc thanh cũ từng làm đã có chỗ mới bằng khói.

### Khay

![Khay: chữ đã chép, tệp đang giữ và ảnh chụp](../results/os160/scene-keep.png)

Ba thứ bạn cầm tạm nằm trong một bảng: **chữ** đã chép, **tệp** đang giữ và **ảnh** chụp màn hình.

- Kéo tệp thả vào dải là tệp nằm trong khay. Tệp vẫn ở chỗ cũ, khay chỉ nhớ nó.
- Từ khay kéo tệp ra ứng dụng khác, hoặc bấm để mở.
- Gõ để tìm ngay trong bảng. Ghim để một dòng chữ không bị đẩy đi.
- Mở bằng Win+V, từ Điều khiển, hoặc chuột phải trên nền.

### Không gian

![Ba không gian, mỗi cái là một màn hình nhỏ](../results/os160/scene-desks.png)

Mỗi không gian là một màn hình thu nhỏ có đúng các cửa sổ của nó. Chọn vài cửa sổ đang mở rồi bấm vào ô trống là giữ lại. Bấm vào không gian đã giữ thì mọi cửa sổ về đúng chỗ, ứng dụng đã đóng thì mở lại. Có thể đặt tên, thêm tệp từ khay, và hoàn tác bằng Ctrl+Z.

### Một ô tìm cho tất cả

![Gõ vài chữ ra cả ứng dụng, tệp và không gian](../results/os160/scene-find.png)

Ô tìm của **Start** giờ tìm cả ứng dụng, cửa sổ đang mở, tệp, chữ đã chép, không gian, tên bài đang phát và các mục cài đặt. Đang đứng ngoài nền thì cứ gõ, Start tự mở với chữ bạn vừa gõ.

### Trong bảng Hôm nay

Trình phát nhạc có thêm phát ngẫu nhiên, lặp lại, và thanh thời gian kéo được.

### Từ Explorer sang Tệp

Mục **Mở bằng Aether Files** trong menu thư mục mở ngay trong bảng Tệp của Aether đang chạy, không sinh thêm chương trình.

### Đã bỏ

- **Aether Lite**, bản chỉ có thanh Bar chạy cạnh Explorer. Bộ nâng cấp gỡ lối tắt của nó nếu bạn chưa sửa.
- Biểu tượng Aether ở khay hệ thống và menu của nó. Mọi lệnh trong đó có ở chuột phải trên nền và bảng Điều khiển.
- Vài phím tắt chỉ dùng trong cửa sổ Bar cũ.

## Mới trong 1.5: Ai cũng chạm được

### Kéo bảng ra khỏi dải

![Khói cuộn lên theo tay rồi tụ thành bảng](../results/os150/pull.png)

Nắm một viên trên dải rồi **kéo lên**. Khói cuộn lên theo tay, và bảng tụ lại đúng bằng quãng tay đã đi.

- Dừng giữa chừng thì khói đứng lại ở đó và vẫn thở nhẹ. Kéo ngược xuống thì nó tan ra.
- Thả khi chưa được nửa đường: bảng tan về dải. Hất nhẹ lên thì nó tự tụ nốt.
- Bảng đang mở cũng đẩy lại được: nắm chỗ trống trên bảng rồi **kéo xuống**.
- Bấm như cũ vẫn mở như cũ.

### Dùng được mà không cần nhìn

Trình đọc màn hình như Narrator giờ nghe được **dải, Start và mọi bảng**. Mỗi nút có tên, công tắc báo bật hay tắt, thanh trượt báo số, dòng chữ được đọc theo hàng. Thông báo mới cũng được đọc lên.

### Dùng được mà không cần chuột

| Phím | Việc |
|---|---|
| Win+T hoặc Win+B | Đứng vào dải |
| ← → | Đi dọc dải. Trên thanh trượt thì chỉnh từng 5% |
| Enter, Space | Mở, bật, tắt |
| Phím Menu | Menu của ứng dụng đang đứng |
| Esc | Ra khỏi dải, hoặc đóng bảng |

Chỗ phím đang đứng sáng lên đúng như khi có tay ở đó.

### Tương phản cao và chữ lớn

![Bảng điều khiển ở chế độ tương phản cao](../results/os150/scene-contrast.png)

- Bật **Tương phản** trong Windows thì Aether bỏ khói: nền một màu, mọi ô có viền, và chỉ dùng bốn màu bạn đã chọn trong Windows. Đây là nơi duy nhất Aether có màu khác trắng, đen, xám.
- **Cỡ chữ** trong Windows làm cả dải lẫn bảng lớn lên theo, tới 160%.

### Màn hình cảm ứng

Chạm để bấm, giữ lâu là chuột phải, vuốt để sang trang, vuốt bảng xuống để đóng, vuốt từ dải lên để kéo bảng ra. **Mới thử bằng thao tác giả lập, chưa thử trên màn hình cảm ứng thật.**

### Sập lúc vừa đăng nhập

Trước đây nếu Aether sập trong vài giây đầu, các ứng dụng khởi động cùng máy chưa kịp mở sẽ bị bỏ quên. Giờ Aether mở tiếp đúng từ chỗ dừng, không ứng dụng nào bị mở hai lần.

## Mới trong 1.4: Khói sống

### Bừng sáng

![Sáu khoảnh khắc của lần mở đầu tiên](../results/os140/dawn.png)

Mở Aether lên là thấy trời tối. Một điểm sáng lóe ở mép nhật thực, vành sáng chạy vòng ra hai phía, tia nắng bung ra, rồi khói dâng từ sàn lên thành sóng. Cả cảnh dài khoảng **4 giây**.

- Dải và đồng hồ có mặt ngay từ đầu. Không phải chờ cảnh này xong mới bấm được.
- Mỗi bầu trời sáng lên theo kiểu riêng: mặt trời của **Than** mọc từ dưới lên, hố đen của **Vực** hiện vành trước rồi mới văng đĩa khí ra.
- Chỉ chạy khi mở Aether, không chạy lại lúc thoát game. Bật giảm chuyển động trong Windows thì bỏ qua hẳn.

### Vực: bầu trời thứ năm

![Hố đen với đĩa khí](../results/os140/scene-vuc.png)

Một hố đen. Bên trong đen tuyệt đối. Quanh nó là đĩa khí nóng nhìn gần ngang mặt, chỗ gần tâm chạy nhanh hơn nên bị kéo thành vệt. Nửa đĩa phía sau không khuất được: ánh sáng của nó bị bẻ cong lên trên, thành vòng cung phía trên hố. Khói và bụi quanh đó cũng bị kéo lệch theo.

### Cầm lấy ánh sáng

![Nhật thực được kéo sang trái, đồng hồ nằm lọt bên trong](../results/os140/scene-carried.png)

Nắm mặt trời, nhật thực, hành tinh hay hố đen rồi **kéo đi đâu tùy bạn**. Nó nặng, nên theo tay chậm một nhịp và trôi thêm một đoạn khi thả.

- Tia nắng, bóng đổ và ánh trên khói đi theo chỗ mới.
- Thả gần chỗ cũ thì nó tự về. Bấm hai lần cũng đưa nó về.
- Mỗi bầu trời nhớ chỗ riêng, kể cả sau khi mở lại.
- Kéo ngang qua đồng hồ vẫn **đọc được giờ và ngày**: đã thử cả năm bầu trời, mỗi bầu trời ba chỗ.

### Cửa sổ rẽ khói

![Khói cuộn thành sóng sau khi một cửa sổ đi qua](../results/os140/scene-tow.png)

Kéo một cửa sổ bất kỳ ngang màn hình thì nó đẩy khói đi trước, kéo khói theo sau và để lại sóng cuộn. Aether chỉ hỏi Windows cửa sổ đang ở đâu, **không đụng vào chương trình đó**. Buông tay chừng 3,5 giây thì khói lại đứng yên như trước.

### Vẫn nhẹ như cũ

- Bốn bầu trời cũ trên Intel UHD: **5,19 ms**, bằng bản 1.3 đo xen kẽ. Phần mới nằm trong shader riêng, chỉ dùng tới khi cần.
- Bầu trời Vực: 5,40 ms cho cùng phần đó, và thêm khoảng 0,6 ms ở phần tính khói.

## Mới trong 1.3

### Ba thể của khói

![Dải khi không có tay, khi tay tới gần và khi tay đã tới](../results/os130/states.png)

Kính chỉ có một thể. Khói có ba, và chúng là **cùng một vật** chứ không phải ba hình thay nhau.

| Thể | Khi nào | Trông ra sao |
|---|---|---|
| **Khói** | Không có tay quanh đó | Không còn viền. Chỉ là chỗ khói đậm hơn, nếp khói trôi qua quyết định nó dừng ở đâu |
| **Sương** | Tay cách khoảng 300 đơn vị trở vào | Mép gom dần theo từng bước tay tới gần |
| **Khối đặc** | Tay đã tới | Băng đen với viền sáng như trước |

- Tụ lại nhanh, tan ra chậm. Tay tới nơi thì nó đã là khối, nên không phải chờ.
- **Chữ đọc được ở cả ba thể.** Đo ngay chỗ dải nằm, trong lớp sương sáng nhất của cả bốn cảnh: thấp nhất 9,4:1.
- **Không tốn thêm GPU cho bảng.** Phần tan ra là một shader riêng, chỉ những viên thuốc đang tan mới dùng. Trên Intel UHD: 5,15 ms, bản trước 5,16 ms.
- Mỗi viên thuốc tự tụ theo khoảng cách của riêng nó, nên tay lướt dọc dải kéo theo một làn đặc chạy cùng.
- Các bảng luôn là khối đặc, vì mở ra là để đọc.
- Không thích thì chọn dock **Khối**, hoặc bật giảm chuyển động trong Windows: dải luôn đặc.

## Mới trong 1.2

### Tiếng Anh

![Trang Diện mạo bằng tiếng Anh, có nút VI và EN](../results/os120/scene-en-tray.png)

Aether nói được hai thứ tiếng: Việt và Anh.

- **Đổi tại chỗ** bằng nút VI | EN ở trang Diện mạo hoặc bảng chào. Mọi bảng, dải và khay đổi ngay, không cần mở lại.
- Người đang dùng Aether giữ tiếng Việt. Người mới được chào bằng ngôn ngữ của Windows, từ bộ cài cho tới Desktop.
- Tên tệp, tên ứng dụng, thông báo và bài hát **không bao giờ bị dịch**.
- Ngày tháng, số thập phân và số nhiều theo đúng cách viết của từng thứ tiếng.

![Bảng Tệp bằng tiếng Anh, tên tệp giữ nguyên](../results/os120/scene-en-files.png)

Trong gói có thêm [hướng dẫn ngắn bằng tiếng Anh](guide.en.md). Hướng dẫn đầy đủ vẫn bằng tiếng Việt. Khi tìm kiếm, từ gõ vào được hiểu bằng cả hai thứ tiếng.

### Đường lui chắc hơn khi Aether làm shell

Hai lỗi tìm ra khi thử lại 1.2, đều có từ 0.38:

- **Aether bị kết thúc nhưng Windows chưa dọn xong tiến trình.** Trước đây phần canh giữ đợi mãi và Explorer không lên. Giờ nó đợi tối đa 3 giây rồi mở lại, mất khoảng 11 giây kể cả lúc phát hiện.
- **Không mở lại được sau một lần sập**, ví dụ khi phần mềm diệt virus đang giữ tệp. Explorer vẫn lên, nhưng một hộp báo lỗi ở lại chờ bấm. Giờ lý do được ghi vào nhật ký và lần đó tính là một lần sập.

## Mới trong 1.1

### Làm việc với tệp ngay trong bảng

![Chọn nhiều tệp](../results/os110/scene-files.png)

Trước đây muốn đổi tên hay xóa thì phải mở giao diện cũ hoặc Explorer. Giờ mọi việc nằm trong bảng Tệp.

- **Bấm vào icon** của một dòng để chọn nó. Ctrl và Shift chọn thêm như thường lệ.
- Dải dưới cùng đổi theo việc đang làm: chép, cắt, đổi tên, giữ trong khay, bỏ vào thùng rác.
- **Kéo** một dòng thả vào thư mục khác trong bảng, hoặc ra ứng dụng khác.
- **Hoàn tác** được 20 việc gần nhất, kể cả sau khi đã đóng bảng.
- Bảng tự cập nhật khi ứng dụng khác thêm hoặc bớt tệp trong thư mục đang mở.

| Phím | Việc |
|---|---|
| Ctrl C, Ctrl X, Ctrl V | Chép, cắt, dán. Dùng chung với Explorer |
| Ctrl Z | Hoàn tác |
| Ctrl N | Thư mục mới |
| Ctrl A, Ctrl Space | Chọn hết, chọn dòng đang đứng |
| F2 | Đổi tên. Đuôi tệp được giữ nguyên |
| Delete | Bỏ vào thùng rác |
| F5 | Đọc lại thư mục |

![Đặt tên thư mục](../results/os110/scene-naming.png)

### Windows làm phần nặng

- Tệp bị xóa nằm trong **Thùng rác của Windows**, không phải một chỗ riêng của Aether.
- Trùng tên thì Windows hỏi như bình thường. Aether không tự ghi đè tệp nào.
- Gộp vào một thư mục trùng tên thì **không hoàn tác được**, vì làm vậy sẽ lấy đi cả tệp có sẵn. Aether báo ngay lúc đó.
- Tệp quá lớn, không vào được thùng rác, thì Windows hỏi trước khi xóa hẳn.
- Bấm Delete khi chuột chỉ đang lướt qua một dòng thì dòng đó mới được chọn. Bấm lần nữa mới xóa.

## Mới trong 1.0

### Mực khói theo RAM

| RAM đang dùng 20% | RAM đang dùng 95% |
|---|---|
| ![Khói cạn](../results/os100/scene-dry.png) | ![Khói đầy](../results/os100/scene-wet.png) |

Lớp sương ở đáy màn hình sâu theo lượng RAM đang dùng. Máy nhẹ thì trời trong, máy đầy thì khói dâng.

- **Thổi một ứng dụng nặng đi**, hoặc đóng nó, thì khói rút xuống rõ rệt trong vài giây rồi dừng ở mực mới.
- Không thêm con số nào lên màn hình. Muốn xem số thì mở **Hiệu năng → RAM**.

### Khói đóng và mở mịn hơn

![Khói lúc đóng một bảng](../results/os100/scene-waft.png)

- Chữ tan trước, thân khói tan sau. Không còn mảnh chữ đọc dở trôi trong khói.
- Chỗ khói gập lại không còn đường răng cưa.
- Khói rủ từ mép bảng cuộn lại như hơi đá lạnh, không thẳng như rèm.
- Dải ở đáy luôn nhìn thấy trong lúc bảng tụ lại.

### Lần mở đầu tiên

![Chọn bầu trời](../results/os100/scene-hello.png)

Người dùng mới được chọn bầu trời và thấy ba thao tác nên biết. Bảng này chỉ hiện một lần. Bạn đã dùng bản trước thì sẽ không thấy nó.

### Máy yếu và máy khác

- **Không có GPU phù hợp**: bản tĩnh đã được vẽ lại cho cùng kiểu với bản khói. Đồng hồ không còn bị đóng khung, bảng có viền sáng.
- **Nhật ký lỗi** nằm ở `%LOCALAPPDATA%\AetherSmoke\journal.txt`. Nó ghi giờ, tên GPU và vị trí lỗi trong mã. Nó không ghi tên cửa sổ hay tên tệp, và Aether không gửi nó đi đâu.
- Tệp chạy không còn chứa đường dẫn của máy đã dựng ra nó.

## Mới trong 0.39

### Khay hệ thống của Aether

![Khay hệ thống](../results/os39/scene-guests.png)

Khi Aether là shell và không có Explorer, ứng dụng gửi icon khay thẳng cho Aether.

- Mở **Điều khiển**, bấm mũi tên ở góc dưới. Icon giữ màu gốc; từ bảy ứng dụng trở lên thì xếp thành lưới.
- Bấm trái, bấm đúp và bấm phải đến ứng dụng như ở khay của Windows, menu của ứng dụng tự mở.
- Lời nhắn của ứng dụng vào danh sách thông báo của Aether. Bấm vào thì ứng dụng nhận được.
- Ứng dụng tắt đột ngột thì icon tự biến mất.

Khi Explorer vẫn chạy, nút này mở khay của Windows như trước.

### Phím Win

Aether nhận các phím này khi **Điều khiển → Diện mạo → Phím Windows mở phần của Aether** đang bật:

| Phím | Mở |
|---|---|
| Win | Start |
| Win+E | Tệp |
| Win+S, Win+Q | Tìm kiếm |
| Win+A | Điều khiển |
| Win+N | Thông báo |
| Win+V | Khay tạm |
| Win+Tab | Cửa sổ đang mở |
| Win+T, Win+B | Đứng vào dải, rồi dùng ← → Enter |
| Win+Shift+S | Chụp vùng |
| Win+D | Hiện hoặc ẩn Desktop |
| Win+1 đến Win+5 | Năm ứng dụng ghim đầu của dock |

Win+L, Win+mũi tên và mọi phím khác vẫn thuộc Windows. Không có Explorer thì Aether nhận thêm Win+R, Win+M, Win+X, Win+I, Win+P, phím âm lượng và phím nhạc.

### Không làm

Aether không thay ứng dụng mở thư mục mặc định. Bảng Tệp dùng để tìm và mở nhanh, chưa thay được Explorer khi chép, kéo và sửa nhiều tệp, nên đổi mặc định sẽ làm việc khó hơn.

## Mới trong 0.38

### Đăng nhập thẳng vào khói

Aether giờ có thể làm **shell của riêng một tài khoản Windows**, không cần Explorer. Mặc định là tắt. [Cách thử trên một tài khoản riêng](43-dang-nhap.md).

- Aether mở các mục khởi động cùng máy của bạn, việc mà Explorer vẫn làm.
- Nó báo cho Windows khi màn hình đã sẵn sàng, để màn chào nhường chỗ.
- Cửa sổ thu nhỏ nằm trong dock, không rơi xuống góc màn hình.

### Bốn đường lui

- Thanh Aether lỗi một lần: nó tự mở lại. Lỗi thêm lần nữa: Explorer mở ngay trong phiên đó.
- Hai lần đăng nhập liền không thành: shell cũ được đặt lại hẳn.
- **Ctrl+Alt+F10**: thoát Aether và mở Explorer.
- **Ctrl+Shift+Esc**: Task Manager của Windows, không phụ thuộc Aether.

Giá trị shell cũ được ghi lại trước khi đổi. Nếu nơi khác đã đặt shell khác sau đó, Aether không ghi đè.

## Mới trong 0.37

### Khởi động cùng máy

![Danh sách khởi động cùng máy](../results/os37/scene-boot.png)

Mở **Hiệu năng → RAM → Khởi động cùng máy**.

- Mỗi dòng là một ứng dụng Windows mở lúc đăng nhập, kèm RAM nó đang dùng ngay lúc này. Gạt công tắc để bật hoặc tắt, có hiệu lực từ lần đăng nhập sau. Ứng dụng đang mở không bị đóng.
- Aether đổi đúng chỗ mà Task Manager đổi. Nó không xóa mục nào.
- **Bị khóa**: phần bảo mật của Windows, Riot Vanguard và FACEIT. Mục cài cho cả máy cũng chỉ xem được, vì Aether chạy với quyền thường.
- "Ứng dụng không còn" nghĩa là mục vẫn nằm đó nhưng chương trình đã bị gỡ.

### Sổ hoàn tác

Trước mỗi lần đổi, Aether ghi giá trị cũ vào `%LOCALAPPDATA%\AetherSmoke\undo-v1.json`. Không ghi được sổ thì nó không đổi. **Trả lại** đưa mọi mục về đúng giá trị ban đầu, trừ mục đã được bạn hoặc Windows đổi ở nơi khác sau đó.

### Dịch vụ chạy ngầm

Trang này cho biết vài dịch vụ hay gặp đang chạy hay không, và tắt đi thì mất gì. Aether không tự tắt dịch vụ: việc đó cần quyền quản trị, còn toàn bộ svchost trên máy thử chỉ chiếm 174 MiB. Nút ở cuối trang mở cửa sổ Dịch vụ của Windows.

## Mới trong 0.36

Từ bản này, khói cho thấy máy đang nặng ở đâu, và bạn thổi được phần nặng đi.

### Mây quanh ứng dụng nặng

![Mây dày dần quanh các biểu tượng nặng trên dock](../results/os36/scene-weights.png)

Ứng dụng đang mở và dùng trên 250 MB có mây sau biểu tượng. Càng nặng, mây càng rộng và dày, đậm nhất ở khoảng 2 GB. Không có số hay màu cảnh báo. Số chính xác nằm trong **Hiệu năng → RAM**.

### Thổi đi và gọi lại

- **Kéo biểu tượng** của cửa sổ lên khỏi dock rồi thả. Thả gần dock hoặc bấm Esc thì nó về chỗ cũ.
- Hoặc bấm chuột phải rồi chọn **Thổi đi**, hoặc bấm hai lần vào một dòng trong trang RAM.
- Aether **chỉ xin ứng dụng đóng lại**, giống như bấm dấu X. Ứng dụng vẫn hỏi lưu tài liệu và vẫn được từ chối. Aether không bao giờ ép tắt.
- Ứng dụng đã thổi nằm ở đầu trang RAM cho tới khi thoát Aether. Bấm vào để gọi lại. Chrome, Edge, Brave, Vivaldi và Opera được yêu cầu mở lại các thẻ của lần trước.
- Trang RAM ghi "còn chạy nền" nếu ứng dụng đã đóng cửa sổ nhưng vẫn giữ RAM.

Aether **không thổi** những thứ sau: cửa sổ lệnh (đóng là mất việc đang chạy), trò chơi, trình duyệt đang mở nhiều cửa sổ, và ứng dụng mà Aether không mở lại được.

### Nhường chỗ khi bị khuất

![Trang RAM với một ứng dụng đã thổi và công tắc nhường chỗ](../results/os36/scene-ledger.png)

Công tắc này nằm trong trang RAM và **mặc định tắt**. Khi bật, ứng dụng không ai thấy trong 1 phút sẽ chạy tiết kiệm điện, và Windows lấy RAM của nó trước nếu máy thiếu. Mở lại cửa sổ thì mọi thứ trở về như cũ sau khoảng 1 giây. Thoát Aether cũng vậy.

Ứng dụng đang phát tiếng, đang tải hay ghi dữ liệu, trò chơi, bộ gõ tiếng Việt, công cụ AI, OBS, Teams và Zoom không bị đụng tới.

## Mới trong 0.35

Bản này có ba việc: cho biết RAM đang nằm ở đâu, biến mất khi bạn chơi game, và bớt RAM trên Intel. Aether **không đổi gì trong Windows** để làm ba việc đó.

### Sổ cân

![Trang RAM trong bảng Hiệu năng](../results/os35/scene-ledger.png)

Mở **Hiệu năng** rồi bấm ô RAM.

- **Gom theo ứng dụng.** Một trình duyệt có hai mươi tiến trình vẫn là một dòng. Chương trình phụ như WebView2, node hay cửa sổ lệnh được tính cho ứng dụng đã mở nó.
- **Ba phần trên một thanh**: ứng dụng, nhân Windows cùng trình điều khiển, và phần dùng chung mà Windows không cho biết là của ai.
- **So với lúc đăng nhập.** Khoảng 3 phút sau khi Aether mở, nó cân máy một lần cho phiên đăng nhập đó. Số xám bên cạnh mỗi dòng là phần tăng hoặc giảm từ lúc ấy, chỉ hiện khi lệch từ 32 MB.
- Mỗi lần cân ghi RAM, CPU, GPU và số tiến trình vào `%LOCALAPPDATA%\AetherSmoke\ledger-v1.json`, giữ 60 lần gần nhất. Tệp có tên ứng dụng, chỉ nằm trên máy này và không được gửi đi đâu.

Việc cân do một tiến trình riêng làm trong khoảng 4 giây rồi thoát, để thư viện đo của Windows không nằm lại trong bộ nhớ của Aether.

### Chế độ game

![Khói đang bị hút vào vòng đèn](../results/os35/scene-breath.png)

- Khi một ứng dụng chiếm toàn màn hình trên 2,5 giây, khói bị hút về vòng đèn rồi tắt. Aether trả lại toàn bộ bộ nhớ đồ họa và ngừng vẽ.
- Thoát game thì khói thở trở lại.
- Đang chơi mà mở một bảng bằng phím tắt thì khói dậy cho bảng đó rồi ngủ tiếp.
- Video toàn màn hình ngắn hơn 2,5 giây không làm gì cả.
- Thông báo từ công cụ AI đến trong lúc chơi được giữ lại trong Hôm nay, đảo không hiện lên.

Khi một cửa sổ che kín màn hình khoảng 4 giây, Aether cũng trả bớt bộ nhớ đồ họa của phần khói không ai thấy.

## Mới trong 0.34

### Ánh sáng

![Sương trong 0.34](../results/os34/scene-suong.png)

- **Nhật hoa.** Quanh vòng sáng của cảnh Sương và Rạng có những luồng sáng trắng dài ngắn khác nhau, mọc ra từ mép và đổi dáng rất chậm. Khi có nhạc, chúng sáng theo nhạc.
- **Vệt sáng theo tay trên vòng đèn.** Đưa tay lại gần, một vệt sáng thứ hai hiện trên vòng ở phía tay rồi trượt theo. Tâm trắng, hai đầu tách nhẹ thành phổ, giống viền của các bảng.
- **Nhìn quanh căn phòng.** Tay sang trái hoặc phải thì các lớp khói lệch nhau theo khoảng cách: sương sát kính trượt nhiều, bức tường xa gần như đứng yên. Tay dừng ở đâu thì góc nhìn nằm lại ở đó.

![Vệt sáng theo tay trên vòng đèn](../results/os34/scene-halo.png)

### Cùng một khói trên mọi máy

- **Cắm hay rút sạc không đổi cách vẽ.** Aether chọn chip đồ họa theo phần cứng: chip đang nối với màn hình, và nếu có nhiều thì chip nhẹ nhất. Trước đây máy không có đồ họa Intel chọn chip theo việc lúc mở có cắm sạc hay không, nên rút sạc sau đó vẫn giữ chip lớn thức.
- **Màn hình chuyển sang chip khác thì khói đi theo** trong cùng phiên.
- **Tiết kiệm pin của Windows** giờ vẫn theo tay ở khoảng 60 lần mỗi giây thay vì 30. Phần còn lại của phòng cập nhật thưa hơn.
- **Tự cân theo sức máy.** Aether đếm số khung tới trễ. Nếu chip đuối kéo dài, nhịp về khoảng 60, vì 60 đều nhìn mượt hơn 90 giật. Nếu vẫn đuối, căn phòng được tính và vẽ từng phần, còn vùng quanh tay đi trước. Độ phân giải và số lớp khói không đổi. Mỗi lần thử lên lại mà không được thì lần sau chờ lâu hơn. [Số đo khi chip bị chiếm](#khi-chip-đồ-họa-bận).
- **Chỗ xa tay chỉ vẽ lại theo tốc độ nó trôi.** Trước đây cả phòng được vẽ lại khoảng 60 lần mỗi giây mỗi khi có tay.
- **Không phụ thuộc hãng.** Một bài kiểm tự động vẽ cùng một cảnh bằng bộ dựng hình phần mềm của Windows rồi so từng điểm ảnh với chip thật. Trên máy thử hai ảnh lệch trung bình 0,085 trên 255 mức và không điểm nào lệch quá 12.
- Máy không có chip Direct3D 11 thì dùng khói tĩnh, như trước.

## Mới trong 0.33

### Khói có chiều sâu

Khói cũ là một mặt phẳng loãng dần. Khói mới được tính theo chiều sâu, từ bức tường phía xa tới mặt kính, và **lớp gần che bóng lớp xa**.

![Bảy lớp khói, từ xa tới gần](../results/os33/layers.png)

Mỗi tấm là một lớp của cùng một khung hình. Lớp 2, 4, 5 và 6 được làm sáng lên, và hạt bụi được phóng to, để nhìn thấy khi đứng riêng.

| Lớp | Là gì | Tạo ra chiều sâu bằng cách nào |
|---|---|---|
| 1. Đèn | Một vòng sáng trong căn phòng tối | Mọi lớp sau đều lấy ánh sáng từ đây |
| 2. Sợi | Hai màn khói mỏng, xoắn thành sợi khi nhìn nghiêng | Hai màn trôi khác tốc độ. Chỗ sợi đi ngang đèn thì sáng lên |
| 3. Sương nặng | Bốn tấm khói lạnh dưới sàn, mỗi tấm có cỡ cuộn, tốc độ và độ cao riêng | Mỗi tấm nằm trong bóng của các tấm phía sau, mép mỏng thì cháy sáng |
| 4. Tia | Ánh sáng lọt qua khói, nhìn từ bên cạnh | Khói dày để lại vệt tối trong không khí |
| 5. Tay | Một nguồn sáng và một luồng gió nằm **trong** khói | Mặt cuộn quay về phía tay thì sáng, mặt kia tối |
| 6. Bụi băng | Hạt li ti ở hai khoảng cách | Hạt gần trôi nhanh hơn hạt xa, chỉ hiện ở nơi có ánh sáng |
| 7. Bảng | Băng đen, dày, có khói ở hai độ sâu bên trong | Mép bẻ cong căn phòng phía sau, sợi bên trong lệch nhau theo tay, bảng đổ bóng lên sương |

Mỗi lớp có thông số riêng: cỡ cuộn, tốc độ, độ cao, độ đặc, độ xoáy, nếp gấp, bóng và độ sáng ở mép.

### Thao tác dồn dập

| Trước đây | Bây giờ |
|---|---|
| Bật tắt bảng liên tục thì nền hiện ô vuông | Khói từng được tính theo ô 8 × 8, mỗi khung một phần, nên khi khói đổi nhanh thì ô mới nằm cạnh ô cũ. Giờ mỗi hình khói được tính trọn vẹn rồi mới hiện, và hình này hòa dần sang hình kế tiếp |
| Tên biểu tượng trên dock nhảy loạn, chữ tràn ra ngoài thẻ | Chữ và thẻ là một khối, trượt cùng nhau. Thẻ nới đủ rộng trước rồi chữ mới hiện, và tên cũ tắt hẳn trước khi tên mới lên |
| Tên biểu tượng đè lên bảng đang mở | Có bảng ở đó thì tên không hiện |
| Vệt sáng chạy đuổi theo chuột trong bảng | Vệt sáng đứng yên tại từng hàng, hàng cũ tắt trong lúc hàng mới sáng |
| Bấm lại khi bảng đang tan thì có hai bảng chồng nhau | Khói đang bay gom lại thành chính bảng đó |
| Chữ biến mất trước rồi khói mới tan | Chữ nằm trong khói và bị cuốn đi cùng khói |
| Nhiều bảng cùng tan làm hình khựng lại | Các đám khói thay phiên nhau vẽ, bảng đang mở được ưu tiên |
| Lâu lâu hình đứng 30 đến 120 ms khi mở bảng, rê tay hay đổi cảnh | Trình điều khiển đồ họa không còn biên dịch lại shader giữa lúc vẽ, xem dưới đây |

**Vì sao hình từng đứng.** Trình điều khiển đồ họa Intel đọc bảng tham số của mỗi lần vẽ và tự dựng một bản shader riêng cho từng kiểu nội dung. Một bảng mở ra, bàn tay chạm vào khói hay một cảnh mới đều đổi kiểu nội dung đó, và việc biên dịch chạy ngay trên luồng vẽ. Trong một phiên thử với bộ nhớ đệm trống, riêng lớp khói chính bị biên dịch lại ít nhất 12 lần, mỗi lần 40 đến 80 ms.

Giờ tham số đi theo đường dữ liệu thường, thứ mà trình điều khiển không soi. Mỗi shader chỉ còn được biên dịch một lần, và lần đó diễn ra lúc khởi động, trước khung hình đầu tiên. Khói vẫn giống bản trước khi sửa, lệch nhiều nhất 1 trên 255 mức sáng, và chi phí GPU của từng công đoạn không tăng quá 4%.

### Chuột phải ở đâu cũng có câu trả lời

| Bấm chuột phải lên | Có gì |
|---|---|
| Nền | Năm cảnh, các công cụ (Tệp, không gian làm việc, cửa sổ, clipboard, ảnh chụp, hiệu năng), Diện mạo, Chỉ hiện dock và Về Windows |
| Cửa sổ trên dock hoặc trong Hôm nay | Nửa trái, toàn màn hình, nửa phải, thu nhỏ, mở thêm cửa sổ, ghim, sang màn hình kia, đóng |
| Ứng dụng trên dock hoặc trong Start | Mở, các cửa sổ đang có, quyền quản trị, nơi chứa, ghim hoặc bỏ ghim |
| Tệp | Mở và nơi chứa |
| Mạng Wi-Fi hoặc thiết bị Bluetooth đã biết | Nối, ngắt, **quên mạng** hoặc **bỏ ghép đôi**. Hai việc cuối phải nhấn hai lần |

Menu cũ của Windows không còn xuất hiện trong Desktop. Phím Apps trên bàn phím mở cùng menu này.

### Dock, Start và phím Windows

- **Kéo để đổi chỗ.** Giữ một ứng dụng trên dock rồi kéo ngang, các biểu tượng khác tự dạt ra. Thả thì nó nằm lại ở đó và thứ tự được lưu. Kéo ra xa dock hoặc nhấn Esc thì nó về chỗ cũ. Đổi chỗ một ứng dụng có sẵn của Windows cũng ghim nó.
- **Ứng dụng từ Microsoft Store** có mặt trong Start và ghim được vào dock.
- **Phím Windows bấm một mình mở Start của Aether.** Các tổ hợp như Win+E hay Win+L vẫn thuộc Windows. Tắt bằng **Phím Windows mở Start này** trong Điều khiển › Diện mạo.

### Nhiều màn hình

- Khói phủ mọi màn hình. Tắt bằng **Khói trên mọi màn hình** trong Điều khiển › Màn hình và nguồn.
- Màn hình có tay được vẽ ở mọi khung. Màn hình kia dùng phần thời gian còn dư, mỗi lần một nửa, nên hai màn hình không giành nhau một khung.
- Dải có thể chuyển sang màn hình khác: chọn hình màn hình nhỏ trong cùng trang đó. Rút màn hình ấy ra thì dải trở về màn hình chính.
- Độ sáng, tần số và độ phân giải trong trang này thuộc về màn hình đang chứa dải. Màn hình ngoài nhận độ sáng qua DDC/CI nếu nó hỗ trợ.
- **Độ phân giải** được đổi thử trong 15 giây. Không bấm **Giữ** thì màn hình tự trở lại như cũ, kể cả khi bạn không còn nhìn thấy gì.

### Sửa thêm

- Bấm vào nền không còn đẩy Desktop lên trước các cửa sổ đang mở.
- Khói rơi từ bảng hòa vào sương dưới sàn. Trước đó chỗ hai loại khói gặp nhau có mép rách răng cưa, và một menu mở ở giữa màn hình kéo khói phía dưới thành cột.
- Khi chip đồ họa vừa thức dậy hoặc bị chậm, khói nền cập nhật thưa hơn một chút để thứ bạn đang chạm vẫn theo kịp màn hình. Hình vẽ không giảm chất lượng.
- Bảng tìm kiếm đã đóng ba giây thì trả lại bộ nhớ vẽ của nó.

## Mới trong 0.32.1

- **Mở và đóng là khói thật.** Mở: một làn khói được thổi tới, cuộn lại rồi tụ thành bảng. Đóng: gió cuốn bảng đi, khói xoáy, kéo thành sợi và tan. Hướng, tâm xoáy và dáng cuộn khác nhau ở mỗi lần. Bảng không còn co lại hay bị xé mép.
- Khói bay được ra ngoài khung bảng 84 đơn vị, và không cản tay: trong lúc nó tan, bạn bấm vào đâu cũng tới đúng thứ ở dưới.
- Hết vệt màu hình chữ nhật quanh bảng đang đóng.
- Bảng đang mở hoặc đóng chạy theo nhịp màn hình. Trước đó nó bị giữ ở khoảng 82 khung mỗi giây, và 27 ở chế độ tiết kiệm.
- Dock ở chế độ tiết kiệm không còn trễ nhịp.

![Bảng Điều khiển lúc đóng](../results/os33/scene-waft.png)

## Mới trong 0.32

- **Gió.** Cả căn phòng có chung một luồng gió: thở nhẹ, thỉnh thoảng giật, vài phút đổi chiều một lần, và tay vung nhanh thì đẩy được nó. Khói lượn quanh dock và bảng như không khí lượn quanh vật cản, rối lại ở phía khuất gió, lớp gần trôi nhanh hơn lớp xa.
- **Đảo thông báo.** Một giọt khói ở mép trên màn hình. Nó chỉ xuất hiện khi có chuyện: mã xác minh, tin nhắn, thư, bài hát mới, âm lượng, và khi **Claude, Codex hoặc Antigravity** làm xong hay chờ bạn trả lời.
- **Cài đặt ngay tại chỗ.** Wi-Fi, Bluetooth, loa, màn hình, chế độ nguồn và phiên làm việc nằm trong bảng Điều khiển.
- **Tệp.** Duyệt thư mục trong một bảng khói, có các thư mục quen thuộc, ổ đĩa kèm dung lượng còn trống và tìm ngay khi gõ.
- **Hiệu năng.** Bảng đo CPU, GPU, bộ nhớ, ổ đĩa, mạng, và phần Aether đang dùng.
- **Alt+Tab bằng khói**, với hình sống của từng cửa sổ.
- Dải ở đáy cân lại: dock ở chính giữa, hai bên đối xứng, một khoảng cách duy nhất.

## Triết lý

> **Khói không có màu. Ánh sáng đi qua nó mới có.**

Kính cho thấy thứ ở phía sau nó. Khói cho thấy **ánh sáng và bàn tay**. Vì vậy Aether không làm mờ hình nền rồi gọi đó là giao diện. Cả màn hình là một căn phòng tối có một nguồn sáng, và mỗi thành phần là một chỗ khói tụ lại đủ đặc để viết lên.

1. **Đêm là nền.** Thân viên thuốc, bảng và thẻ gần như đen tuyệt đối. Nội dung không phải cạnh tranh với hình nền.
2. **Một nguồn sáng.** Khi không có ai, vệt sáng trên viền của mọi viên thuốc nằm ở phía quay về nguồn sáng của cảnh, và khẽ trôi như mọi thứ làm bằng không khí.
3. **Ánh sáng đi tìm bàn tay.** Đưa chuột tới gần, vệt sáng trượt dọc theo viền đến chỗ gần tay nhất rồi đợi ở đó. Nó đi vòng quanh viền, không bao giờ băng ngang qua chữ. Các viên thuốc bên cạnh cũng quay về phía tay, yếu dần theo khoảng cách.
4. **Màu là câu trả lời.** Tâm vệt sáng luôn trắng. Hai bên tách ra ấm và lạnh, như ánh sáng qua tinh thể băng. Không có tay thì gần như không có màu. Không thành phần nào có màu riêng.
5. **Khói có thớ.** Không khí xoáy kéo khói thành màn mỏng, và màn mỏng nhìn nghiêng là sợi. Sợi chạy xuyên qua cả phòng lẫn bên trong bảng, sáng lên ở nơi có ánh sáng và thưa dần ở giữa bảng để không chen vào chữ.

## Ngôn ngữ thiết kế

| Nguyên tắc | Trên màn hình |
|---|---|
| **Đậm đặc là thứ bậc** | Thứ quan trọng hơn thì khói đặc hơn. Tab đang chọn là chỗ đặc nhất trong thanh tab. Không cần thêm viền hay màu nền riêng. |
| **Thẻ dưới tay thì sáng viền** | Trong bảng, vệt sáng chuyển từ viền bảng sang đúng thẻ đang được chọn, bằng chuột hoặc bàn phím. Chỉ một chỗ sáng hết mức tại một thời điểm. |
| **Gió có thật** | Mọi lớp khói đi theo cùng một luồng gió và tránh vật cản. Chọn Lặng gió, Gió nhẹ hoặc Gió mạnh trong Điều khiển › Diện mạo hoặc menu chuột phải trên nền. |
| **Khói nhớ bàn tay** | Rê chuột để lại một vệt cuộn xoáy rồi từ từ trôi về. Bấm tạo một vòng sóng. Mở ứng dụng thì khói bốc lên từ biểu tượng. |
| **Ngưng tụ, không bật tắt** | Bảng tới như một làn khói rồi tụ lại, chữ hiện sau cùng. Khi đóng, chữ đi trước rồi khói bị cuốn đi. Không lần nào giống lần nào. Nút lún nhẹ dưới ngón tay. |
| **Chỉ trắng, đen, xám** | Không có màu nhấn. Thứ đang bật là nền trắng chữ đen, thứ đang tắt là xám. Bảng màu của khói chỉ chứa độ sáng. Phổ màu duy nhất trong shell nằm ở mép ánh sáng và không mang ý nghĩa nào. Icon ứng dụng giữ nguyên màu gốc. |
| **Icon cho chức năng, chữ cho nội dung** | Chữ dành cho tên mạng, tên bài hát, tin nhắn và con số. Nút chỉ có icon. Rê chuột hoặc dùng phím tới đâu, một dòng chú thích trong bảng nói tên nút đó. |
| **Một bộ kích thước** | Bo góc ngoài 20, ô bên trong 14, nút nhỏ 10. Chữ 12, 14 và 20, nét đậm vừa, khoảng chữ hơi khít. |
| **Luôn đọc được** | Khói dưới chữ tự tối lại khi luồng sáng đi qua. Kiểm thử tự động yêu cầu chữ trắng đạt ít nhất 7:1 trên chỗ sáng nhất. |

Năm cảnh khác nhau ở nguồn sáng, dáng khói và chỗ đặt đồng hồ, cùng một tông xám: **Sương** là nhật thực, đồng hồ góc trái trên. **Tĩnh** là đường chân trời của một hành tinh, đồng hồ ở giữa. **Than** là mặt trời thấp chìm nửa trong sương, đồng hồ góc phải trên. **Rạng** là trăng non, đồng hồ góc trái dưới. **Vực** là hố đen, đồng hồ góc trái trên.

**Logo** là chữ A gồm hai làn khói bốc lên từ một đốm sáng. Nó có mặt trên dock, trong khay hệ thống, trên tệp chạy và trong Bar, đều vẽ từ cùng một bộ đường cong nên nét ở mọi cỡ.

Khi nhạc đang phát, khói sáng nhẹ theo mức âm lượng đầu ra. Aether chỉ đọc một con số mức đỉnh từ Windows, không ghi âm, và bỏ qua trong chế độ riêng tư.

Aether dùng nhân, trình điều khiển và nền tảng ứng dụng của Windows đang có. Bản này cài Desktop, Bar, Files và bộ giám sát phục hồi cho tài khoản hiện tại. Bộ cài không thay thế nhân Windows, tạo ISO, gỡ thành phần hệ thống hoặc thay đổi dịch vụ bảo mật.

## Chọn cách dùng

**Dùng thử trước** bằng cách giải nén gói Core rồi mở Aether Desktop.cmd. Nhấn **Ctrl+Alt+F10** để trả lại taskbar. Aether Quiet.cmd dùng khói tĩnh. Thoát phiên cũ trước khi đổi chế độ. Hồ sơ Desktop dùng chung giữa bản di động và bản đã cài trong cùng tài khoản.

**Cài trực tiếp:** mở Aether-Smoke-1.10.0-Setup.exe rồi bấm **Cài đặt**. Cài xong Aether tự mở. Nếu Aether đang chạy, bộ cài tự đóng nó trước. Bộ cài nặng khoảng 4 MB, chỉ cài cho tài khoản hiện tại và không cần quyền quản trị. Cần Windows x64 từ build 19044. Bản này chưa ký số nên SmartScreen có thể cảnh báo.

![Bộ cài một nút](../results/os1100/setup.png)

Nút **Tùy chọn** mở cảnh, kiểu chuyển động, tự mở khi đăng nhập và các thay đổi trong Windows. Mọi thay đổi trong Windows đều tắt sẵn. **Rạng** và **Vực** chọn ngay trên Desktop.

**Cài qua AME Wizard** là đường thử nghiệm dành cho máy ảo hoặc tài khoản thử. Dùng [AME Wizard](https://amelabs.net/), chọn tệp Aether-Smoke-1.10.0-Playbook.apbx, chọn chế độ chuyển động, rồi hoàn tất cửa sổ Aether Setup. Chỉ dùng một cách cài cho một tài khoản. Playbook không được AME xác minh. Bản này cần phiên Windows có giao diện tương tác. Chưa dùng được để tích hợp vào ISO hoặc chạy cài đặt tự động không người giám sát.

## Nâng cấp từ 0.28.0 đến 1.9.0

Với bản đã cài bằng Aether Setup, mở Aether-Smoke-1.10.0-Setup.exe rồi bấm **Nâng cấp**. Bộ cài yêu cầu tối thiểu 32 MiB trống để thay hai tệp chạy. Hồ sơ, workspace, lối tắt Aether Smoke, tùy chọn đăng nhập và các giá trị Windows ban đầu được giữ lại. Lối tắt Aether Lite của các bản trước 1.6 được gỡ. Bản di động dùng thư mục mới, không chép đè vào thư mục đã cài.

Nếu bị gián đoạn, mở lại chính bộ cài vừa dùng và bấm **Kiểm tra và xử lý**. Bản ghi upgrade-v1.json và bản sao .upgrade-prev giúp phục hồi hai tệp cũ trước khi ghi nhận thành công, hoặc dọn bản sao sau khi cài thành công. Đừng xóa các tệp này bằng tay. Nếu tệp trên đĩa đã thay đổi từ bên ngoài, bộ cài sẽ dừng để tránh ghi đè. Bản nâng cấp cũng tự thêm Aether vào danh sách ứng dụng của Windows để gỡ.

## Đổi bộ icon

Khi Desktop có tiêu điểm, nhấn **F8** để chuyển kiểu. Hoặc nhấp phải lên nền và chọn kiểu dock. Aether lưu lựa chọn riêng cho tài khoản hiện tại, độc lập với bốn cảnh Sương, Tĩnh, Than và Rạng.

| Kiểu | Khi nghỉ | Khi rê chuột |
|---|---|---|
| **Gốc** (mặc định) | Logo từ gói ứng dụng Windows hoặc tệp chạy, đặt trên thanh hẹp bo tròn | Biểu tượng gần con trỏ nâng lên và lớn dần |
| **Khối** | Logo trên nền than chì, gờ sáng và bóng đổ | Cả khối nổi lên, hai ô bên cạnh chuyển động nhẹ |
| **Khói bạc** | Biểu tượng bạc trên nền bán trong suốt | Màu gốc hiện dần theo khoảng cách rồi rút đi khi rời chuột |

Từ trái sang phải có Start, Aether Files, năm ô ứng dụng và Tìm kiếm. Những ứng dụng đã ghim trong Aether được ưu tiên. Kéo một ô để đổi chỗ. Các ô trống dùng Notepad, Calculator, Paint, Terminal và Snipping Tool nếu đã cài, hoặc tiện ích khác có sẵn trên máy. Biểu tượng có thể khác giữa các bản Windows. Bên phải đường phân cách là các cửa sổ đang mở. Vạch sáng chỉ cửa sổ đang hiện, chấm xám chỉ cửa sổ thu nhỏ. Giữ chuột trên ô để đọc tên.

Bảng Không gian, Khay và Tệp trên Desktop mở được từ menu chuột phải trên nền. Muốn xem nhanh từng kiểu, nhấn **F7** trước rồi dùng **F8**.

## Thu gọn giao diện

**F7** khi Desktop có tiêu điểm chuyển qua lại giữa bố cục đầy đủ và **Chỉ hiện dock**. Cách khác là nhấp phải lên nền, chọn **Chỉ hiện dock**. Trong chế độ này, các viên thuốc hai bên dock và đồng hồ đều nhường chỗ cho nền và ngừng nhận nhấp chuột. Nút Aether trên dock vẫn mở Start. Aether nhớ trạng thái F7 cho lần mở tiếp theo. Tùy chọn **Dock nhỏ / tiêu chuẩn** vẫn hoạt động độc lập.

Giao diện dùng tỷ lệ hiển thị Windows của màn hình đích, có giới hạn để nằm trong vùng làm việc. Chiều rộng dock phụ thuộc số cửa sổ, kiểu icon và chế độ nhỏ hay tiêu chuẩn. Bấm trên toàn ô biểu tượng. Tắt phóng to khi rê chuột trong menu nhấp phải nếu muốn các biểu tượng giữ nguyên kích thước.

## Điều chỉnh chuyển động

- **Theo màn hình** là chế độ GPU thích ứng. Khi rê chuột, Aether lấy tần số của màn hình chứa cửa sổ. Màn hình 165 Hz có khoảng 6,06 ms mỗi khung. Khi nền không có thao tác, khói giảm về khoảng 24 lần cập nhật mỗi giây và tạm nghỉ khi cửa sổ khác ở trước.
- **GPU tiết kiệm** hướng tới 30 lần cập nhật khói mỗi giây khi tương tác và khoảng 6 khi nghỉ. Tốc độ thực phụ thuộc bội số nguyên của chu kỳ màn hình. Dock vẫn ưu tiên phản hồi ở nhịp màn hình. Khi Windows bật tiết kiệm pin, khói theo tay ở khoảng 60 lần mỗi giây và khoảng 12 khi nghỉ. Cắm hay rút sạc không đổi gì.
- **Khói tĩnh** giữ một trường mật độ dựng sẵn trên CPU. Nếu chuyển từ GPU bằng F6, tiến trình giữ lại thiết bị đồ họa để dùng cho lần bật lại. Muốn khởi động nhẹ nhất, thoát Desktop rồi mở Aether Quiet.cmd hoặc chọn khói tĩnh trước khi khởi chạy. Quiet giữ chế độ tĩnh trong suốt phiên.
- **F6** chuyển lần lượt giữa ba chế độ khi Desktop có tiêu điểm. Menu chuột phải trên nền hiện tần số mà Windows cung cấp và có lựa chọn trực tiếp. Khi Windows tắt hoạt ảnh vùng nội dung, bảng, dock và trường khói bỏ chuyển động nội suy. Thao tác vẫn có hiệu lực.
- Aether đọc lại tần số khi đổi màn hình. Dải nằm ở màn hình chính cho tới khi bạn chọn màn hình khác. Aether không tự đổi tần số của hệ thống.

## Desktop

| Vùng | Thao tác |
|---|---|
| Nút Aether trên dock | Mở **Start**. Gõ tên ứng dụng có hoặc không dấu, dùng mũi tên, Enter hoặc Esc. Gõ phép tính như `200 + 15%` hoặc `5 km sang mi`, địa chỉ mail, địa chỉ web hoặc `hẹn 20` thì câu trả lời hiện ngay dòng đầu. Ứng dụng đã ghim nằm ở hàng trên cùng. Lăn chuột hoặc bấm mũi tên để sang trang. |
| Viên thuốc nhạc | Bấm tên để mở Hôm nay, bấm nút bên phải để phát hoặc tạm dừng. Kết nối media trong Core được trì hoãn đến khi cần. |
| Viên thuốc hạn mức AI | Cho biết Codex và Claude còn bao nhiêu phần trăm. Bấm để mở bảng **Hạn mức AI**: tài khoản Codex đang dùng với hai hạn mức và giờ đầy lại, Claude, Antigravity, rồi các tài khoản khác trong Codex Switcher, tài khoản còn nhiều nhất đứng trước. Bấm một tài khoản để mở Codex Switcher. Ẩn hoặc hiện bằng menu chuột phải. |
| Viên thuốc CPU và bộ nhớ | Hiện khi không có nhạc. Bấm để mở **Hiệu năng**: đồ thị một phút của CPU, GPU, bộ nhớ, đĩa và mạng, các ứng dụng dùng nhiều nhất và phần của chính Aether. Mở được cả từ bảng Điều khiển. |
| Viên thuốc mạng, loa, pin | Mở **Điều khiển**. Trang đầu có mạng, nguồn, âm lượng, độ sáng và các nút tắt. Mỗi nút dẫn vào một trang ngay trong bảng, Esc để quay lại: **Wi-Fi** (bật tắt, danh sách mạng, nhập mật khẩu, ngắt), **Bluetooth** (bật tắt, tìm, ghép đôi, nối tai nghe), **Âm thanh** (chọn loa, âm lượng chung và từng ứng dụng), **Màn hình và nguồn** (độ sáng, tần số, độ phân giải, chế độ nguồn, màn hình chứa dải), **Diện mạo** (gió, chuyển động, kiểu dock và các tùy chọn của dải) và **Phiên làm việc** (khóa, ngủ, đăng xuất, khởi động lại, tắt máy, trở về Windows). Đăng xuất, khởi động lại và tắt máy phải nhấn hai lần. Wi-Fi cơ quan cần đăng nhập, đèn đêm và mạng dây vẫn mở Cài đặt của Windows. |
| Viên thuốc Hôm nay | Hiện thứ và ngày, hoặc số thông báo mới. Bấm để mở **Hôm nay**: trình phát, hạn mức AI, khay tạm, thư, thông báo, cửa sổ đang mở và lịch tuần. Hẹn giờ vẫn còn: gõ `hẹn 20` trong Start, đồng hồ đếm sẽ hiện ở đây cho tới khi xong. |
| Mã xác minh | Khi một thông báo Windows chứa mã, viên thuốc Hôm nay hiện mã đó. Bấm để sao chép. Mã chép theo cách này được đánh dấu để Windows không đưa vào lịch sử clipboard hoặc đồng bộ đám mây. |
| Thư | Tab thư gom thông báo từ ứng dụng mail, có nút soạn thư và nút mở hộp thư. |
| Đồng hồ | Nhấp để mở Hôm nay. |
| Sương, Tĩnh, Than, Rạng, Vực | Chọn bằng hình thu nhỏ trong Điều khiển hoặc trong menu nhấp phải. Khói mới lan ra từ chỗ bạn bấm. Đổi nguồn sáng, dáng khói, vị trí đồng hồ và mặc định của dock. Lựa chọn hiệu năng được giữ riêng. |
| Kéo mặt trời, nhật thực, hành tinh hoặc hố đen | Đặt ánh sáng ở chỗ khác. Con trỏ thành bàn tay khi nắm được. Bấm hai lần để nó về chỗ cũ. Mỗi cảnh nhớ chỗ riêng. |
| Dock | Các ô chính và tối đa năm cửa sổ gần đầu danh sách. Rê chuột để xem nhãn. Giữ trên cửa sổ khoảng 330 ms để yêu cầu hình xem trước DWM. Nhấp để kích hoạt, nhấp giữa để thu nhỏ, nhấp phải để mở menu của nó. Ctrl+Z hoàn tác bố cục. Kéo ngang năm ô ứng dụng để đổi chỗ. |
| Khay | Chữ đã chép, tệp đang giữ và ảnh chụp trong ba thẻ. Thả tệp vào dải để giữ. Bấm để chép hoặc mở, bấm ghim để giữ lại, bấm × để thôi giữ, Delete và chuột phải cũng dùng được. |
| Không gian | Bấm ô vuông để chọn cửa sổ, hoặc bấm nút chọn tất cả, rồi bấm một không gian trống để giữ. Bấm không gian đang mở để cất, bấm lần nữa để gọi lại. Dấu ba chấm có gọi lại, cất và đóng để trả RAM, lưu đè, đổi tên, thêm tệp từ khay và bỏ. Hàng màn hình nhỏ ở cuối bảng xếp các cửa sổ theo bố cục đó. |
| Kéo một cửa sổ chạm vào dải | Sương dâng lên với các ô trong đó. Trượt dọc dải để đổi bố cục, nhấc tay lên để chọn ô, thả để xếp, Esc để thôi. Sau đó kéo cạnh một cửa sổ thì các cửa sổ kế bên đổi cỡ theo. Nút **Hoàn tác** sáng trên dải trong 9 giây. |
| Aether Files trên dock | Mở **Tệp**. Gõ để tìm trong thư mục, Enter hoặc bấm để mở, Backspace để lên một bậc. Bấm vào icon của một dòng để chọn, rồi chép, chuyển, đổi tên hoặc bỏ vào thùng rác bằng dải ở dưới. |
| Ứng dụng của Aether | Gõ `aether` trong Start để thấy cả tám. Bấm chuột phải trên dải để ghim. Thả tệp vào cửa sổ để mở. F11 cho đầy màn hình, Ctrl+W để đóng. |
| Đảo ở mép trên | Bấm để tới nơi vừa báo, ví dụ cửa sổ Claude. Rê chuột vào để giữ lại và xem thêm, bấm phải để bỏ. Khi một cửa sổ che Desktop, đảo thu thành một viên nhỏ có giờ. Tắt viên này bằng **Giờ ở mép trên khi bị che** trong Điều khiển › Diện mạo. Trong ứng dụng toàn màn hình nó ẩn hẳn. |
| Chuyển cửa sổ | Alt+Tab, Shift để đảo chiều, Esc để hủy. Ctrl+Alt+K mở thủ công. Mỗi ô là hình sống của cửa sổ. Có thể giữ Alt+Tab Windows khi cài đặt. |
| Phím tắt Desktop | Ctrl+Alt+Z mở Start, B mở Điều khiển, W mở Không gian, H mở Khay, G đưa Desktop lên trước, E mở Files, Space tìm kiếm. Tất cả các phím này dùng cùng Ctrl+Alt và tùy thuộc khả năng đăng ký của Windows. |

Mã và thư lấy từ thông báo của Windows, nên cần bấm **Kết nối Windows** một lần và ứng dụng mail phải bật thông báo. Aether không đăng nhập vào hộp thư, không đọc nội dung thư ngoài phần có trong thông báo và không gửi gì ra ngoài.

### Aether biết AI làm xong bằng cách nào

Claude Code và Codex tự ghi nhật ký phiên trên máy. Khoảng 2,5 giây một lần, Aether đọc phần mới thêm ở cuối tối đa sáu nhật ký gần nhất, và chỉ lấy hai thứ: loại sự kiện (đã xong, hay đang chờ trả lời) và tên thư mục dự án. Nội dung trò chuyện không được giữ, hiện hay gửi đi.

Antigravity không ghi sự kiện như vậy. Aether chỉ thấy tệp của nó ngừng thay đổi, nên đảo ghi "đã dừng" chứ không ghi "đã xong".

Bấm vào đảo sẽ đưa cửa sổ của công cụ đó lên trước nếu tìm thấy.

### Hạn mức AI lấy từ đâu

Aether đọc các tệp mà công cụ AI đã ghi sẵn trên máy, khoảng 20 giây một lần. Nó không gọi mạng và không dùng khóa đăng nhập nào.

| Công cụ | Nguồn | Điều cần biết |
|---|---|---|
| Codex | Nhật ký phiên trong `.codex/sessions`, ghi lại sau mỗi câu trả lời | Số thuộc về tài khoản đang được chọn lúc đó. Tài khoản chưa dùng trên máy này trong khoảng 8 ngày gần đây hiện dấu gạch. Khi một hạn mức qua giờ đầy lại, Aether hiện 100%. |
| Codex Switcher | Tên, gói, tài khoản đang chọn và lần dùng cuối trong `accounts.json` | Tệp này cũng chứa khóa đăng nhập. Aether bỏ qua các trường đó, không giữ và không chép lại. |
| Claude | Bản lưu hạn mức gần nhất của Claude Code trong `.claude.json` | Claude Code chỉ cập nhật bản lưu này thỉnh thoảng. Số cũ hiện mờ, và cửa sổ 5 giờ đã qua thì ghi "Chưa có số mới". |
| Antigravity | Không có | Bản hiện tại chỉ giữ hạn mức trong bộ nhớ của nó. Bảng nói rõ điều đó thay vì đoán. |

Aether chỉ lưu phần trăm và giờ theo mã tài khoản trong `usage-v1.json`, không lưu tên. Chế độ riêng tư thay tên bằng số thứ tự.

## Phạm vi thay đổi và hoàn tác

- Ba tệp chạy và một bản của bộ cài nằm ở `%LOCALAPPDATA%\AetherSmoke\Core`. Một lối tắt vào Start Menu của tài khoản. Khi chọn tự mở, một lối tắt bổ sung vào thư mục Startup cá nhân. Chương trình không ghi đè Winlogon. Desktop chỉ tạm ẩn taskbar chính. Explorer vẫn thuộc Windows. Phím Windows bấm một mình mở Start của Aether chỉ trong lúc Desktop đang chạy, và tắt được.
- Có thể chọn riêng nền tối của ứng dụng, nền tối Windows, tắt hiệu ứng trong suốt, hiện đuôi tệp và mở Explorer ở This PC. Các thay đổi này nằm trong HKCU, có thể cần đăng nhập lại và phụ thuộc build Windows.
- Hai tùy chọn chuyển động dùng SystemParametersInfoW, gồm giảm hoạt ảnh vùng nội dung của Windows và kéo khung thay cho toàn bộ cửa sổ. Aether tôn trọng tùy chọn giảm chuyển động của Windows.
- Tùy chọn **Thêm Aether Files vào menu thư mục** tạo mục riêng trong HKCU\Software\Classes\Directory\shell. Trên Windows 11, thử **Hiển thị thêm tùy chọn** ở menu chuột phải. Chỉ hỗ trợ thư mục trên ổ gắn vào máy. Thư mục mở trong bảng Tệp của Aether đang chạy. Nếu Aether chưa chạy thì nó được mở. Không đổi ứng dụng mở thư mục mặc định.
- Trước khi ghi, Setup tạo `Core\install-v1.json` chứa giá trị cũ, giá trị dự kiến và mã băm tệp. Hồ sơ Desktop lưu trong `%LOCALAPPDATA%\AetherSmoke\desktop-v1.json`. Không xóa bản ghi khi còn cần hoàn tác.
- **Để gỡ**, vào **Cài đặt → Ứng dụng → Ứng dụng đã cài đặt → Aether Smoke → Gỡ cài đặt**. Không cần giữ lại tệp bộ cài, một bản nằm cạnh Aether. Sau khi gỡ, tệp đó còn lại trong thư mục tạm của Windows, khoảng 4 MB. Bản cài từ 0.28.0 đến 0.31.0 có thể nâng cấp trực tiếp như hướng dẫn trên. Bộ cài giữ các giá trị đã được đổi sau khi cài. Nếu hồ sơ Desktop đã thay đổi, bản cũ trước cài đặt được giữ dưới dạng .bak nếu có. Workspace và tài liệu cá nhân được giữ lại.
- Nếu cả hai tiến trình bị kết thúc cùng lúc khiến taskbar không trở lại, dùng Ctrl+Shift+Esc để mở Task Manager và khởi động lại Windows Explorer. Nếu Explorer đã thoát, mở tác vụ mới explorer.exe. Ctrl+Alt+F10 chỉ kết thúc phiên Desktop. Những tùy chọn cài đặt còn lưu cho tới khi gỡ.

## Kết quả kiểm thử

[Xem năm cảnh và kéo để so với 1.9](condensate.html). Ảnh cảnh xuất từ chính renderer với dữ liệu mẫu.

### Đã kiểm và chưa kiểm

- Đạt: test và lint của Core và Sessions, khói trên Intel, chế độ game, thổi và gọi lại, mục khởi động, mực khói theo RAM, đăng nhập giả lập kể cả khi Aether chết lúc vừa mở, chết mà không dọn được, **hoặc chết khi mới mở được một phần các ứng dụng khởi động cùng máy**, sập, treo và mất phần canh giữ, bảng chào, khay với một chương trình thật, **tạo, đổi tên, xóa và hoàn tác tệp** trong một thư mục thử, **đổi sang tiếng Anh rồi đổi lại** khi đang chạy, thu gọn khi bị che, bấm loạn, ba thể khói liền mạch theo khoảng cách của tay, cầm ánh sáng kéo đi, một cửa sổ được kéo ngang làm khói cuộn theo, **một trình đọc thật (UI Automation) đi qua dải và bảng, bấm, bật và gõ**, **đi hết dải chỉ bằng phím**, **kéo bảng ra, thả giữa chừng, hất lên, đẩy xuống**, **giữ và thả tệp trong Khay, giữ một không gian rồi gọi lại hai cửa sổ về đúng chỗ, đổi tên, một ô tìm ra cả ba loại, mở thư mục từ Explorer vào bảng Tệp, tìm ra một tệp nằm sâu ba tầng thư mục**, **cất và gọi lại một không gian 20 lần liền không mất gì, cất rồi đóng ứng dụng và gọi chúng mở lại đúng chỗ**, **chụp vùng màn hình đúng từng điểm ảnh**, **kéo cửa sổ mẫu vào dải, đổi bố cục, chọn ô, thả, kéo khe, hoàn tác, hủy giữa chừng, và một cửa sổ chết ngay trên tay**, **tìm ra và mở cả tám ứng dụng từ Start, hai ứng dụng cùng lúc trên dải, ghim, đóng, mở lại từ ghim, tám lần liền thật vội**, **bản nháp của Giấy và cuộn số của Tính còn nguyên sau khi tắt**, **mở một thư mục khi không có vỏ nào đang chạy**, **mở một bản nhạc bằng Phim rồi để Máy tìm ra nó đang giữ tệp và đóng đúng nó**, **trang Dịch vụ trên các dịch vụ thật của máy, chỉ xem**, [nâng cấp từ bộ cài 1.9.0, hoàn tác và gỡ](../results/os1100/upgrade-test.txt) trong thư mục tạm.
- Ứng dụng hiện ra sau 46 đến 86 ms, lần đầu tiên khoảng 0,3 giây. RAM riêng từ 5,5 MiB (Tính) đến 13,0 MiB (Máy), PDF 48,3 MiB. Trang Dịch vụ đang mở dùng khoảng 1,3% của **một nhân** và 14,3 MiB. [Bảng đầy đủ](45-ung-dung.md#đo-được-gì). **Chưa đo ứng dụng của Windows để so.**
- Số byte đĩa của một tiến trình được so với một tệp 6 MB tự ghi, tổng đĩa được so với bộ đếm của Windows: 49,8 MB và 49,8 MB. Số byte mạng được so với 3.000.000 byte tự gửi **trong nội bộ máy**, chưa so với một công cụ đo mạng khác. Số này tính cả những gì ứng dụng gửi cho nhau ngay trên máy.
- 138 trong 248 tiến trình trên máy này cho biết mạng của mình. Phần còn lại thuộc hệ thống.
- **Chưa dừng hay chạy một dịch vụ thật nào**, vì đó là dịch vụ của máy bạn. Mới thử là Windows từ chối đúng như dự kiến và menu báo cần quyền quản trị.
- Tìm người giữ mất khoảng 0,07 giây cho một tệp và 0,5 giây cho một thư mục 1.500 tệp, tính cả lúc tìm ra đúng tệp nào. Thư mục có hơn 240 thư mục con thì phần dư không được hỏi, và trang nói rõ còn bao nhiêu. **Chưa thử với tệp trên ổ mạng**, và kéo thả vào trang này chưa thử với chuột thật.
- **Chưa thử trong ứng dụng**: quay cả màn hình và một vùng thật, micro, kéo thả bằng chuột, bộ gõ tiếng Việt, trình đọc màn hình, nén và giải nén từ menu, màn hình HDR, PDF có mật khẩu, chữ trong PDF chưa chọn được.
- Đơn vị và tỉ lệ trong Tính là những con số cố định. **Không có tỉ giá tiền tệ**, vì Aether không tự lấy gì từ mạng.
- **Hai màn hình chưa được thử lại từ bản 1.4**: lúc thử, máy chỉ nối một màn hình. Các bản 1.5 đến 1.10 có sửa mã của dải và bảng, nên phần này cần chạy lại khi cắm màn hình ngoài. **Xếp cửa sổ trên màn hình thứ hai chưa thử lần nào.**
- **Không gian có trình duyệt chưa được thử lại.** Gói Sessions lưu và mở lại thẻ của Chrome và Edge. Phần kết nối đạt test tự động, nhưng chưa chạy với trình duyệt thật trên lõi mới.
- Kéo tệp từ Khay sang ứng dụng khác, chuyển bài và kéo thanh thời gian của nhạc chưa được thử với chuột và trình phát thật.
- Một bài thử duyệt mọi bảng ở mọi trang và báo lỗi nếu có **nút nào không có tên** hoặc hai nút trùng nhau.
- Cho trình đọc nghe tốn thêm khoảng 6–8 MiB, chỉ khi có trình đọc đang chạy.
- **Chưa thử với Narrator, NVDA hay một người dùng trình đọc thật.** Bài thử dùng cùng giao diện Windows mà các chương trình đó dùng.
- **Chưa thử trên màn hình cảm ứng và bút thật.** Tương phản cao mới xem qua ảnh dựng với hai bộ màu của Windows, chưa bật thật trên máy này.
- Khói lúc nghỉ không đổi: 5,19 ms mỗi khung trên Intel UHD. Khi cửa sổ tan hoặc đọng lại thì thêm 3,48 ms trên Intel và 0,51 ms trên NVIDIA, trong khoảng một đến hai giây.
- Lớp sương phủ kín màn hình tốn 4,98 ms mỗi khung trên Intel UHD và 0,63 ms trên NVIDIA, chỉ trong lúc bạn đang chọn ô và chưa tới hai giây sau khi thả. Phần khói lúc nghỉ không bị sửa.
- Sương bắt đầu dâng khoảng 0,15 giây sau khi cửa sổ chạm dải. Sau khi thả, bốn cửa sổ mẫu đã nằm ở chỗ mới sau khoảng 10 ms, khói tan hết sau khoảng 1,9 giây.
- Xếp cửa sổ được thử bằng **năm cửa sổ mẫu do bài thử tự kéo**, chưa thử với tay và chuột thật, cũng chưa thử với ứng dụng thật. Ứng dụng nặng có thể vẽ lại chậm hơn. Nút hoàn tác được bấm qua trình đọc màn hình.
- Nếu Windows không báo là bạn đã thả tay thì sương tự rút sau 0,7 giây. Phần này **chưa có bài thử**, vì bài thử không giả được một lần kéo thật.
- Khi thả cửa sổ lúc con trỏ chạm mép màn hình, **tính năng ghim cửa sổ của Windows (Snap) có thể xen vào**. Aether đặt lại cửa sổ vào ô sau đó, nhưng chưa thử với tay thật.
- Phím Esc lúc đang kéo **chưa thử bằng bàn phím thật**. Bài thử chỉ làm lại đúng việc Windows làm sau Esc: trả cửa sổ về chỗ cũ.
- Cửa sổ rời màn hình sau 39–44 ms, về đủ chỗ sau khoảng 0,73 giây. Ứng dụng đã đóng mở lại sau 0,9 giây. Đây là các cửa sổ mẫu nhỏ, **ứng dụng thật nặng hơn sẽ mở lâu hơn**.
- Hình cửa sổ được lấy bằng cách nhờ chính cửa sổ đó vẽ. Ứng dụng nào không vẽ kịp trong 0,17 giây thì tan bằng khói trơn. **Chưa thử với đủ loại ứng dụng thật.**
- Lập chỉ mục 56.658 tên mất 1,3 giây lần đầu và 0,4 giây những lần sau. Lần tìm lâu nhất trong sáu câu thử là 11,4 ms. Đo trên ổ SSD của máy này, **chưa đo trên ổ đĩa quay**.
- RAM lúc nghỉ trên Intel vẫn là 74,4 MiB, **quá ngân sách 50 MiB** và chưa giảm được trong bản này. Trên NVIDIA là 22,7 MiB. Hai số này đo ở 1.6.
- Giờ và ngày được thử với ánh sáng đặt ngay sau lưng, cả năm bầu trời.
- Cửa sổ rẽ khói mới thử bằng một cửa sổ mẫu do bài thử tự kéo, **chưa thử với tay và chuột thật**, cũng chưa đo điện khi kéo lâu.
- Bố cục được dựng thử ở 1024×768, 1366×768, 1920×1080 tỉ lệ 200%, 3440×1440, 3840×2160 và màn dọc 1080×1920. Đây là ảnh xuất từ renderer, **không phải màn hình thật**.
- Mỗi lần thêm một câu mới, bài thử tự báo nếu câu đó **chưa có bản tiếng Anh**, cả trong Aether lẫn trong bộ cài. Bản dịch chưa được người bản ngữ đọc lại.
- Chép và dán qua clipboard được thử ở một phiên cửa sổ riêng, để không đụng clipboard của bạn. **Kéo thả và các tổ hợp Ctrl chưa thử với chuột và bàn phím thật.**
- **Chưa chạy bộ đo đầy đủ** về nhịp, điện và RAM từ 1.0 đến 1.10. Số đo gần nhất nằm trong `results/os35`.
- **Chưa thử với một lần đăng nhập thật**, và phím Win chưa thử với bàn phím thật.
- Chưa thử với game thật, khi chạy pin, trên máy khác, đồ họa AMD và máy yếu.
- Bộ cài **chưa có chữ ký số**, nên Windows SmartScreen sẽ cảnh báo trên máy khác.
- Chưa bấm thử những gì làm gián đoạn máy: Wi-Fi, Bluetooth, loa, độ phân giải, chế độ nguồn, khóa, ngủ và tắt máy.

### Tái lập

- `python tools/preview.py out/look suong=--desktop-native-preview,--rest` xuất một cảnh. Thêm `--tray-preview,--reveal=.6,--gone,--seed=19` để xem một khoảnh khắc lúc bảng đóng. `sh tools/check-shaders.sh` biên dịch và đếm lệnh của từng shader.
- `cargo test --release smoke_cost -- --ignored --nocapture` in thời gian GPU của từng công đoạn.
- `python tools/check-display.py`, `python tools/isolated-multi.py --replace-test --stress` và `python -X utf8 tools/verify-pacing.py` lặp lại phần bố cục, nhịp và phục hồi. Thay `--stress` bằng `--spam` để thử bấm loạn, bằng `--rooms` để thử nhiều màn hình, bằng `--light` để thử kéo ánh sáng và kéo cửa sổ. `--gpu-test --baseline` so với bản trong thư mục `AETHER_BASE`, ví dụ thư mục `Core` của một bản trong `dist`. Thêm `--vapor-intel` hoặc `--vapor-nvidia` để ép một chip. Bài kiểm `burden` (`--ignored`) chiếm chip đồ họa theo biến `BURDEN`, tính bằng ms trên mỗi 16 ms. Các bài này cần `psutil`.
- `python -X utf8 tools/package.py --keep-old --keep-cache` đóng gói và giữ các bản phát hành cũ. `python tools/tidy.py` giữ thư mục nhỏ: xóa bộ nhớ đệm của trình biên dịch khi nó quá lớn, đưa bản phát hành cũ hơn hai bản gần nhất vào Thùng rác, và nén mã nguồn của bản hiện tại vào `out/sources`. Thêm `--dry` để chỉ xem.
