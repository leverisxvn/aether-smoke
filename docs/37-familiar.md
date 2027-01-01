# Familiar 2.0 và thiết kế Aether Smoke

Đã xem [video TikTok do bạn gửi](https://www.tiktok.com/@familiar.app.mx/video/7722640533616610567) từ đoạn mở đầu đến khung kết thúc. Nguồn hình 1080 × 1920, 60 khung/giây, dài 27,9 giây. Phân tích bằng các khung lấy mẫu và các cụm khung dày hơn ở chỗ chuyển nhanh. Chỉ phân tích hình và thao tác nhìn thấy. Video giới thiệu sản phẩm không đủ để xác định cách Familiar can thiệp vào Windows.

| Mốc gần đúng | Quan sát | Ứng dụng vào 0.28 và phần còn mở |
|---|---|---|
| 0–2 giây | Hai Desktop xếp tầng, các cấu hình động khác nhau. Phía trên tách thông tin ứng dụng, cụm trung tâm và trạng thái. Widget ở hai mép. Có hiệu ứng thu cửa sổ về dock. | Ba cụm trên cùng dành cho Start, media và hệ thống. Không gian giữa dành cho khói. Chưa làm biến dạng cửa sổ ngoài tiến trình hoặc thay hiệu ứng DWM khi thu nhỏ. |
| 2–5 giây | Thư viện hồ sơ có xem trước, các cảnh Arcade, Serpent, Prism thay cả hình nền, màu và widget. Có vùng chuyển dạng tròn lan qua màn hình. | Ba hồ sơ Sương, Tĩnh và Than chuyển trong một lần bấm. Mỗi hồ sơ quyết định vị trí widget, sắc khói và cách dock phản hồi. Khi chuyển, trường khói nhận xung và được vẽ lại. Chưa có nhập và xuất thư viện hồ sơ tùy ý hay hiệu ứng quét tròn. |
| 5–9 giây | Dock phóng to theo con trỏ, biểu tượng dạng chấm đổi sang màu khi tới gần, chấm trạng thái, cửa sổ thu nhỏ hiện xem trước. Có lựa chọn vị trí trái, dưới, phải, thanh cỡ, kiểu biểu tượng và công tắc. | Dock dưới có hai cỡ. Độ nâng biểu tượng theo mật độ và lan sang hàng xóm. Cửa sổ có biểu tượng riêng khi lấy được, chấm trạng thái và xem trước DWM. Chưa hỗ trợ dock dọc hoặc nhiều bộ icon. |
| 9–11,3 giây | Cụm trên mở thành thẻ phát nhạc, ảnh bìa, thời lượng, thiết bị âm thanh và nhiều nút. Khoảng 10,6 giây, hai chấm chuyển trang sang lời đồng bộ, có chỉnh độ lệch. | Dùng phiên media sẵn có của Windows qua Bar. Cụm trên có tiến độ, trước, phát, tạm dừng, tiếp và đường vào Hôm nay. Chưa thêm trang lời, ảnh bìa và chỉnh thời điểm lời. |
| 11,3–16,4 giây | Đoạn phim ghi 11 visualizer. Thấy cảnh hành tinh, nét sáng, đường đồng mức, trường chấm và bảng Mix, Light, Color, Desk. Có thể dùng một cảnh làm nền. | Shader thể tích của Aether tạo các biến thể trên cùng trường mật độ. Trạng thái phát làm thay đổi nhẹ độ sáng và độ trôi của khói. Đây là phản hồi trạng thái phát, chưa lấy phổ âm thanh. |
| 16,4–19,4 giây | Widget Studio có khung trống, mẫu đồng hồ chấm, vòng nhịp, phổ, ma trận, hai cỡ Compact và Large, các lớp và bảng thông số. | Đồng hồ, bộ nhớ và hẹn giờ 25 phút dùng dữ liệu trực tiếp. Cặp widget có thể ẩn hoặc hiện. Chưa có trình biên tập lớp, kéo thả hay kích thước riêng từng widget. |
| 19,4–21 giây | Thẻ Now Playing có cỡ, kiểu nền, độ đục, lựa chọn màu theo chủ đề, bìa và gradient. | Ba bảng màu giới hạn ở khói bạc, xám và ánh đồng. Vùng dưới đồng hồ giảm độ chói trong shader. Chưa có bảng pha màu riêng. |
| 21–24,7 giây | Bộ chọn hình dạng băng chuyền chuyển giữa ảnh và Wallpaper Engine, có cảnh lam trừu tượng và rừng. | Aether dùng nền tự tính, không cài thêm chương trình. Chưa có cầu nối Wallpaper Engine. |
| 24,7–27,9 giây | Nhiều biến thể đảo vị trí đồng hồ, widget nhạc, bộ đếm và hình nền trong cùng bố cục. | Hình mẫu của bộ cài lấy trực tiếp từ [Sương](../results/os28/suong.png), [Tĩnh](../results/os28/tinh.png) và [Than](../results/os28/than.png). |

## Quyết định thiết kế

Phần luôn hiện phải có tác dụng khi đứng yên. Đồng hồ và nhãn chỉ xuất hiện ở nơi cần đọc, vùng chọn trong dock hội tụ quanh mục đang trỏ, cửa sổ có chấm trạng thái. Khi không hoạt động, shader giảm nhịp. Khi chuyển sang ứng dụng khác, nền có thể ngừng vẽ. Phần chữ và biểu tượng được cập nhật độc lập ở độ phân giải màn hình.

Hồ sơ thị giác và chế độ hiệu năng là hai lựa chọn riêng. Người dùng có thể giữ vị trí widget mà đổi mức chuyển động khi cài. Hình mẫu trong bộ cài minh họa bố cục GPU. Nền tĩnh có cùng điều khiển với chất liệu khói CPU riêng.

Các hạng mục có giá trị nhất cho lần thử sau là bố trí widget bằng lưới có hoàn tác, đo khung hiển thị thật khi đổi hồ sơ, kiểm thử AME trong máy ảo sạch và kiểm tra nâng cấp, phục hồi sau Windows Update. Chỉ đánh giá thay đổi cấp hệ thống sau khi có số đo đối chứng về khởi động, thời gian đáp ứng, điện năng và mức ổn định.
