# Aether Smoke 0.2 · Đo ứng dụng Rust

Máy thử Windows 11 Home 10.0.26300, Core i7-13650HX, 20 CPU logic, khoảng 15,63 GiB RAM, màn 1920 × 1200 ở 165 Hz nối với GeForce RTX 4060 Laptop. Intel UHD là adapter còn lại. Lab đo ở 1280 × 800. Bar độc lập dùng tỷ lệ DPI của màn hình, kích thước thiết kế 624 × 64 khi gọn, 624 × 452 khi mở.

**Kết quả đáng chú ý.** Trong hai lượt, Lab khi tương tác dùng trung bình 42,0–43,3 MiB RAM thường trú, Bar chạy một mình lúc không có thao tác dùng 32,0–32,1 MiB. Lab mặc định đạt khoảng 59 bước vẽ mỗi giây ở đoạn chạy liên tục. Khoảng khung p95 vượt 16,67 ms, nên chưa thể cam kết 60 Hz đều. Từng EXE có 742.912 byte. Hai tệp giống nhau và có thể chạy riêng.

## Số đo

[Lượt một](../results/v02/process.csv) · [Đo lặp trên bản đóng gói](../results/v02/repeat/process.csv) · [Khoảng khung từng chế độ](../results/v02/summary.csv) · [24 lượt đổi chế độ](../results/v02/transitions.csv). Giữa hai bộ đo Lab có một sửa đổi ở Bar để xử lý phản hồi trễ khi khôi phục cửa sổ. Cả hai số đo Bar độc lập bên dưới đã chạy lại sau sửa đổi.

| Chế độ | WS trung bình lượt 1 / 2, MiB | Private lượt 1 / 2, MiB | CPU máy lượt 1 | GPU 3D lượt 1 | Khoảng khung p95 lượt 1 / 2, ms | Từ gửi sự kiện đến trả về p95 lượt 1 / 2, ms |
|---|---:|---:|---:|---:|---:|---:|
| Bar gọn, không thao tác | 32,11 / 32,00 | 11,07 / 10,81 | <0,01% | 0,04% | — | — |
| Lab tĩnh | 38,49 / 38,45 | 24,18 / 23,96 | <0,01% | 0,00% | — | — |
| Lab mặc định | 43,31 / 42,05 | 28,83 / 27,40 | 2,85% | 0,66% | 17,21 / 17,23 | 13,68 / 14,80 |
| Tiết kiệm + chi tiết thấp | 42,27 / 41,86 | 27,57 / 27,12 | 1,72% | 0,62% | 33,87 / 33,86 | 6,92 / 8,22 |
| Ghép DXGI Intel | 111,22 / 111,82 | 137,92 / 138,27 | 2,38% | 16,47% | 17,21 / 17,24 | 10,03 / 12,22 |
| Ghép DXGI NVIDIA | 60,19 / 61,50 | 71,24 / 72,41 | 1,99% | 1,55% | 17,21 / 17,24 | 9,95 / 9,49 |

WS là [working set của tiến trình](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex), gồm trang dùng chung đang thường trú. Private là PrivateUsage, lượng bộ nhớ riêng đã cam kết. Hai đại lượng có thể khác nhau đáng kể và không cộng với nhau. Không có số đo cùng điều kiện trên Smooth hoặc Oriel. Tuyên bố trong bài giới thiệu không dùng để xếp hạng.

## Phương pháp và cách đọc

- EXE release, đo tuần tự bằng [profile.py](../tools/profile.py). Lấy mẫu CPU, RAM và engine khoảng 0,5 giây một lần, tính trung bình RAM và tải 3D sau giây đầu. CPU tính từ chênh lệch thời gian kernel + user chia cho thời gian thực và 20 CPU logic. 2,85% toàn máy tương đương khoảng 57% một CPU logic. Số 0 trong CSV nghĩa là bộ đếm không ghi nhận chênh lệch trong cửa sổ lấy mẫu.
- Chỉ số GPU là trung bình giá trị lớn nhất trong các engine 3D mang PID của ứng dụng tại mỗi lần lấy mẫu. Không tính mọi hoạt động của DWM, bộ nhớ GPU hay năng lượng. Mô phỏng khói dùng CPU ở cả ba đường vẽ. Intel khác adapter màn hình, chưa tách riêng chi phí driver và chuyển bề mặt. Dùng WIC cho bản mặc định để giữ RAM thấp trên máy này.
- Mỗi lượt chủ động phát lại quỹ đạo bốn giây kèm 60 thông điệp đổi A/B gửi cho đúng HWND. Tính p50, p95, p99 từ lúc bắt đầu hai khung liền kề trong khoảng 0,5–4 giây. Dùng thứ hạng làm tròn lên. [Lượt mặc định](../results/v02/default.csv) và [lượt lặp](../results/v02/repeat/default.csv) đều ghi nhận đủ 60 mốc sự kiện. Input có thể đánh thức bộ chờ sớm, nên chế độ tiết kiệm có thể trả về nhanh dù ít khung hơn. Không suy ra số khung nhìn thấy từ số lần vẽ.
- Độ trễ đo từ ngay trước PostMessageW đến khi lệnh cập nhật bề mặt hoặc Present trả về. Không có số đo chuột vật lý, quét màn hình, nhấp tới photon. Không đo độ trễ chuyển cửa sổ bằng con số này.
- Bar thử không thao tác trong khoảng tám giây, có cả hoạt ảnh lúc xuất hiện và chu kỳ kiểm tra tín hiệu. Chế độ idle của Lab chủ động chặn chuyển động ngay khi khởi tạo để cô lập đường chờ. Trong phiên bình thường chương trình còn chạy khoảng 15 giây sau lần nhập cuối nếu không chọn chạy liên tục. Bộ đo thời gian khung bắt đầu sau khi dựng xong khung đầu, nên không đo startup.
- Mỗi lượt chạy dài lặp các quỹ đạo trong khoảng một phút, không bơm chuỗi thông điệp A/B. Dữ liệu thô [lượt 1](../results/v02/soak.csv) và [lượt 2](../results/v02/repeat/soak.csv). Mỗi lượt ghi nhận 3.564 lần vẽ, đỉnh WS 44,36 và 44,32 MiB. Khoảng khung chậm nhất trong dải phân tích lần lượt 18,84 và 21,47 ms. Không lỗi tiến trình trong hai lượt. Số đo ngắn chưa loại trừ rò rỉ hay hạ xung trong phiên tám giờ.
- Đổi Lab ↔ Bar 12 vòng trong **cùng một tiến trình**, đỉnh WS lấy mẫu 55,82 MiB. Lần 1 và 12 khi trở lại Lab lần lượt khoảng 54,03 và 55,77 MiB. Bộ nhớ dùng chung, bộ đệm và trạng thái phiên khác chạy từng EXE riêng. Không lấy RAM của Bar gọn làm số đo cho mọi tình huống.

## Kiểm tra hành vi

16 kiểm thử Rust qua, gồm tác động của tay còn lại sau khi thả, giới hạn hạt, màu trung tính, tua dựng lại, ngắt thao tác 1.000 vòng, thứ tự sự kiện, hẹn giờ, mã và phân trang. [Thử hai tiến trình](../results/v02/switch-test.txt) xác nhận Bar lọc đúng tiêu đề duy nhất, khôi phục Lab thu nhỏ, đưa lên trước và tự đóng bảng. [Kiểm tra đầu nối](../results/v02/test-signals.txt) dùng dữ liệu nhân tạo cho hai nguồn và hai loại sự kiện.

Chưa thử tích hợp với tài khoản thật, phát nhạc qua mọi nhà cung cấp, thông báo hệ thống, thiết bị chỉ có iGPU và giàn nhiều màn hình. Chưa có bản Blood hoặc Hybrid chạy cùng giao diện và trường hạt mới. [Đối chiếu 0.1](03-ket-qua-benchmark.md) tiếp tục là bằng chứng riêng.
