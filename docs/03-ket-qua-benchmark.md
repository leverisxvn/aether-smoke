# Kết quả đo · Aether Lab 0.1

Ngày 26/12/2026 trên Windows 11 Home 10.0.26300, Core i7-13650HX, 20 CPU logic, khoảng 15,63 GiB RAM Windows nhận được. Intel UHD Graphics driver 32.0.101.6790 và GeForce RTX 4060 Laptop GPU driver 32.0.16.2147. Màn hình 1920 × 1200, Windows báo 165 Hz trên NVIDIA. Intel là đường render khác adapter hiển thị. Kết quả áp dụng cho chiếc laptop này, chưa đại diện mọi iGPU.

**Kết luận thử nghiệm.** Chi phí qua DLL phụ thuộc số lần gọi. Lõi Rust và Blood có khoảng thời gian chạy chồng lấn. Ở cửa sổ thật, tải vật liệu trên Intel là giới hạn lớn hơn thời gian tính lò xo. Giữ Rust làm bản đối chứng, tiếp tục thử Blood và Hybrid theo lô. Chưa đủ cơ sở chọn công nghệ cho Shell.

## 1 · CPU độc lập

[CSV 64 lần chạy](../results/final/cpu.csv) · [Rust](../src/bin/motion.rs) · [Blood](../blood/motion.blood) · [kernel Blood](../blood/kernel.blood)

Một lần làm nóng cho mỗi cấu hình, sau đó 16 lượt mỗi cấu hình, xoay vòng thứ tự. Mỗi lượt là một tiến trình mới với 12.000 tick × 1.024 lò xo f64, hai bước h = 1/240 s mỗi tick. Đích tuần hoàn gồm kéo, đảo nhanh mỗi sáu tick, giữ và hủy. Đo vòng đời tiến trình bằng [GetProcessTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes), tính cả khởi động, in checksum và nạp DLL. CPU là kernel + user. [Peak working set](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) gồm trang resident dùng chung. Mỗi hàng là trung vị, trừ cột min–max.

| Thực thi | Wall ms | Min–max ms | CPU ms | Peak WS MiB |
|---|---:|---:|---:|---:|
| Rust | 46,33 | 45,42–47,43 | 46,875 | 5,17 |
| Blood | 45,72 | 45,11–47,13 | 46,875 | 5,13 |
| Hybrid từng phần tử | 135,07 | 133,35–137,26 | 125,000 | 5,29 |
| Hybrid theo lô | 46,82 | 45,51–47,54 | 46,875 | 5,29 |

Mỗi lượt trả tổng 5925215,622445946 và cùng vị trí, vận tốc kiểm tra với sai số dưới 10⁻⁸. Chuyển từ 12.288.000 lời gọi sang 12.000 lời gọi giảm khoảng **65,3%** thời gian toàn tiến trình Hybrid ở tải này. Cũng thay đổi cách trình biên dịch có thể tối ưu vòng lặp. Không diễn giải chênh lệch thành chi phí cố định của một lệnh FFI. CPU time bị lượng tử hóa khá thô. Khoảng tứ phân vị wall Rust 45,99–46,62 và Blood 45,47–46,42 ms chồng lấn.

**Kiểm chứng đa luồng riêng.** [Rust chia 4 đoạn](../src/bin/parallel.rs) và [Blood PoolTasks.par_map](../tools/parallel.blood) chạy 256 công việc × 4.096 tick. Đối chiếu từng phần tử với đường tuần tự trong mỗi chương trình. Tổng [111,622963506190 và 111,62296350618965](../results/parallel.txt). Khi thử, Blood từ chối gọi trực tiếp hàm @export từ callback thường. Script tạo bản kernel không có thuộc tính export cho phép thử này. Chưa đo khả năng mở rộng khi tăng worker.

## 2 · Cùng bài đo GPU, tách UI

[Trung vị](../results/final/median.csv) · [32 lượt](../results/final/runs.csv) · [CSV và bộ đếm thô](../results/final/) · [C DLL đo](../tools/probe.c) · [driver Rust và Hybrid](../src/bin/field.rs) · [driver Blood](../tools/field.blood)

Bốn cấu hình × hai GPU × bốn lượt theo thứ tự xoay vòng. Mỗi lượt 120 khung làm nóng rồi 720 khung lấy mẫu. Tổng **23.040** khung đo, mọi timestamp hợp lệ. Mỗi tiến trình điều khiển vòng lặp, cập nhật 1.024 trạng thái, dùng vị trí 0, 53 và 120 làm đầu vào hình ảnh. Ba số này được in đến 14 chữ số có nghĩa. Chúng và pixel BGRA ở tâm trùng nhau trên cùng GPU cho từng frame. Kiểm tra tâm không chứng minh toàn ảnh trùng khớp.

Hạ tầng dùng chung nạp HLSL từ tools/field-v01.hlsl, texture BGRA8 960 × 540, chất lượng cao, một draw D3D11, mục tiêu 120 tick/s bằng high-resolution waitable timer. Đo từng khung đồng bộ với readback một pixel để có mốc hoàn tất. Không có HWND, DirectWrite hay Present. Đây là bài cô lập tác vụ, độ trễ của copy và đồng bộ có thể khác xa pipeline nhiều buffer.

* CPU % = thời gian user + kernel chia thời gian thực chia 20 và nhân 100. WS là working set cuối lượt. Cột GPU % lấy trung bình các mẫu PDH engtype_3D theo PID cách nhau khoảng 0,5 s, từ 1,5 đến 6,9 s sau khi khởi chạy. Mỗi tiến trình ngoài màn hình ghi nhận một engine 3D. [Mô hình engine của Windows](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/) phân biệt engine, adapter và bộ nhớ. Đây không phải watt hay tổng tải máy.
* GPU ms đo đoạn Draw bằng hai [D3D11_QUERY_TIMESTAMP](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/ne-d3d11-d3d11_query) trong một disjoint query. Δ là khoảng cách hai lần nhận đầu vào kịch bản. Mốc encode dừng sau khi ghi lệnh, trước copy. Đọc về tính từ nhận đầu vào tới [Map](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11devicecontext-map), đọc và Unmap. Không phải độ trễ chuột đến ánh sáng.
* Với mỗi lượt, percentile lấy phần tử hạng làm tròn lên. Bảng ghi trung vị bốn percentile theo lượt. Cột cuối cộng số lần đọc về vượt 8,33 ms trên tổng 2.880 khung mỗi hàng. Có cả p50, p95, p99 và thời gian từng frame trong CSV.

| GPU · driver | CPU % | WS MiB | GPU % | GPU p95 ms | Δ p99 ms | Đọc về p95 / p99 ms | Quá 8,33 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Intel · Rust | 0,14 | 44,71 | 78,58 | 6,57 | 8,86 | 7,04 / 7,15 | 0 |
| Intel · Blood | 0,08 | 44,56 | 77,09 | 6,57 | 8,85 | 6,97 / 7,15 | 0 |
| Intel · Hybrid từng phần tử | 0,24 | 44,76 | 76,19 | 6,57 | 8,85 | 6,99 / 7,13 | 0 |
| Intel · Hybrid theo lô | 0,18 | 44,74 | 76,57 | 6,57 | 8,86 | 6,98 / 7,14 | 3 |
| RTX · Rust | 0,99 | 40,54 | 7,51 | 1,22 | 8,87 | 3,05 / 5,62 | 12 |
| RTX · Blood | 0,82 | 40,32 | 7,65 | 1,06 | 8,83 | 3,16 / 5,13 | 5 |
| RTX · Hybrid từng phần tử | 1,28 | 40,64 | 9,87 | 1,54 | 8,94 | 3,57 / 6,00 | 15 |
| RTX · Hybrid theo lô | 0,80 | 40,56 | 5,98 | 0,93 | 8,88 | 2,83 / 5,87 | 12 |

**Độ ổn định.** Không có tiến trình benchmark nào lỗi trong bộ đo cuối. Intel có 3 lượt đọc vượt ngân sách, RTX có 44. RTX Rust có p99 đọc về theo lượt dao động 2,37–9,40 ms và một ngoại lệ 64,81 ms. Không quy kết cho ngôn ngữ khi driver, xung nhịp, DWM, tác vụ nền và copy đồng bộ đều có thể ảnh hưởng. Chưa cố định nhiệt độ hay xung, chưa kiểm soát tiến trình khác. Bộ đo chưa đủ dài để kết luận không rò rỉ hay đạt yêu cầu sử dụng tám giờ.

## 3 · Cửa sổ Aether Lab bằng Rust

[Tóm tắt](../results/window/summary.csv) · [bộ đếm và từng khung](../results/window/) · [script](../tools/profile.py)

Mỗi cấu hình chạy một lượt cửa sổ native 1280 × 800, vùng shader 956 × 800, overlay Direct2D và DirectWrite, flip-discard, Present(1). Trong 4 s replay, luồng thử gửi 60 thông điệp WM_APP riêng đến HWND của Lab, luân phiên A/B cách khoảng 53 ms. Mỗi cấu hình nhận đủ 60. **Trễ** tính từ ngay trước PostMessageW đến lúc [Present](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgiswapchain-present) của khung xử lý sự kiện trả về. Có chi phí xếp hàng và có thể có chờ, chưa gồm USB, scanout hoặc phản hồi tấm nền. Không dùng số này để tuyên bố độ trễ người dùng cảm nhận.

Khoảng khung đo từ đầu hai vòng vẽ liên tiếp trong khoảng 0,5–4 s. Tần suất là số lượt vẽ chia 3,5 giây, không xác định bao nhiêu frame DWM thực sự hiển thị. Lấy CPU từ chênh lệch mẫu đầu và cuối trong khoảng 1,35–4,1 s từ khi tạo tiến trình. WS và engine 3D bận nhất theo PID là trung bình các mẫu cùng khoảng. Khi Intel vẽ ra màn hình nối NVIDIA có thể có chi phí liên adapter. Không cộng phần trăm của các engine.

| Chế độ | Lượt/s | Δ p50 / p95 / p99 ms | Trễ p95 ms | CPU % | WS MiB | 3D % |
|---|---:|---:|---:|---:|---:|---:|
| Intel cao | 111,7 | 8,78 / 8,92 / 12,16 | 17,33 | 1,07 | 100,40 | 99,82 |
| Intel gọn | 135,7 | 7,37 / 8,07 / 11,94 | 14,39 | 1,57 | 100,45 | 99,88 |
| Intel gọn + tiết kiệm | 71,4 | 16,90 / 17,24 / 17,33 | 1,92 | 0,86 | 100,30 | 59,11 |
| RTX cao | 159,1 | 6,07 / 11,32 / 12,21 | 12,16 | 1,37 | 50,42 | 9,69 |
| RTX gọn | 161,1 | 6,06 / 11,65 / 12,15 | 15,41 | 1,47 | 50,43 | 7,65 |
| RTX gọn + tiết kiệm | 71,4 | 16,93 / 17,24 / 17,35 | 1,89 | 0,86 | 50,87 | 0,82 |

**Diễn giải.** Ở chế độ gọn, Intel dùng phần dư để vẽ thêm khung. Phím E thêm chờ tới mốc 1/60 s, thông điệp đánh thức sớm. Vì vậy tần suất có thể trên 60 và p95 của khoảng khung vẫn trên 16,67 ms. Thời gian trả về của Present giảm khi hàng đợi ít bận, chưa chứng minh ảnh tới mắt sớm hơn. Chế độ này hạ tải trong phép thử, chưa đo điện năng. Mục tiêu 120 hoặc 144 Hz ổn định chưa đạt theo tiêu chí p99. Cần kiểm tra [PresentMon](https://github.com/GameTechDev/PresentMon), ETW và camera hoặc cảm biến quang.

**Khi nghỉ.** [Một lần vẽ trong 8,013 giây](../results/window/idle.csv) trên RTX. [Từ mẫu 0,50 s đến 8,11 s](../results/window/idle-counters.csv), CPU tích lũy không tăng theo độ phân giải phép đo, các mẫu engine có dữ liệu đều 0%, WS khoảng 48 MiB. Phần thử bỏ qua input ngoài kịch bản để cô lập trạng thái nghỉ. Không kết luận tiêu thụ điện bằng 0.

## 4 · Nghiệm thu tiếp theo

| Chỉ tiêu đề xuất | Cách kiểm tra |
|---|---|
| Nhịp 60 / 120 / 144 Hz | Ngân sách lần lượt 16,67 / 8,33 / 6,94 ms. Đề xuất dành tối đa 40% cho vật liệu tức 6,67 / 3,33 / 2,78 ms ở p95, kiểm tra p99 khoảng hiển thị và frame bị bỏ bằng ETW trên màn hình đúng tần số. |
| Phản hồi | p95 từ sự kiện tới Present trả về dưới hai chu kỳ đích, ghi cả p99. Đo riêng tới photon. Thử 1.000 lần đảo, hủy, nhả, mất capture, không có lệnh muộn hoặc lệnh kép. |
| Trạng thái nghỉ | Sau ổn định, 0 draw định kỳ, CPU <0,1% toàn máy, 3D <1% trong 60 s. Đo riêng nguồn AC, pin, nhiều màn hình, game toàn màn hình. |
| Độ bền | 8 giờ xen kẽ idle và tương tác, 1.000 lần mở đóng, sleep/resume và giả lập mất thiết bị. Không crash, treo, thất lạc lệnh. Đề xuất private bytes sau ổn định tăng dưới 5% và không tăng đơn điệu. |
| Tính công bằng | Cùng scene, shader, kích thước vật lý, đường nhập, font, số glyph, chính sách present. Ít nhất 10 lượt 60 s mỗi cấu hình sau làm nóng với thứ tự ngẫu nhiên theo khối. Giữ log clock, nhiệt, adapter hiển thị và báo khoảng tin cậy theo lượt. |

Mục tiêu trên chưa là cam kết chất lượng. Mọi thay đổi shader hoặc workload phải có một bộ dữ liệu mới. Dữ liệu của lần dò đầu trước chỉnh shader tách khỏi kết quả cuối.
