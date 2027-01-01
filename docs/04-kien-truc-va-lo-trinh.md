# Kiến trúc dự kiến và nhật ký quyết định

## Bổ sung 0.8 · Ứng dụng và thông báo

[Bar 0.8](14-bar-08.md) tách vị trí cửa sổ khỏi quyền khởi động ứng dụng. Khi gọi bàn, Bar nhận dạng lại cửa sổ, khởi động phần thiếu trên luồng nền và gom thao tác di chuyển vào một bước hoàn tác. Windows cung cấp thông báo khi người dùng bật kết nối. Tìm kiếm chỉ ghép thông báo vào bàn hiện tại khi có cùng mã ứng dụng. [Thử nghiệm trên Windows](../results/v08/windows.txt) dùng ứng dụng mẫu có danh tính gói tạm.

## Bổ sung 0.7 · RAM và khôi phục phiên

[Bar 0.7](13-bar-07.md) gỡ trần working set. Compact dùng bộ dựng Rust tối ưu cho RAM, còn DirectComposition giữ thiết bị GPU qua thay đổi DPI và chuẩn bị shader trước khi nhận thao tác. Cả hai dùng cùng mô hình tương tác và lớp chữ. Bố cục bền vững tách dữ liệu vị trí khỏi định danh tiến trình sống. Tìm kiếm nhận ngữ cảnh cửa sổ trước đó và hàng đợi thông báo trong phiên. [Kết quả thử hai phiên](../results/v07/sessions.csv) tách riêng khỏi bài chuyển cảnh.

## Bổ sung 0.6 · Trình bày, bố cục và tìm kiếm

[Bar 0.6](12-bar-06.md) dùng IDCompositionSurface và Direct2D trên D3D11. Giữ đường dự phòng cho máy thiếu hỗ trợ. Đã kiểm tra điểm ảnh hiển thị, vùng nhận chuột và thumbnail DWM trên màn hình thật. Ba nhóm bố cục tạm thời dùng chung định danh cửa sổ và nhật ký hoàn tác. Tìm kiếm cục bộ nhận tên nhóm theo cửa sổ đang mở. Đây là bước thử tổ chức cửa sổ trong Explorer. Chưa thay trình quản lý desktop.

Ưu tiên tiếp theo là đo khởi động lạnh trên nhiều máy, giảm thêm bộ nhớ cam kết và xác thực hành vi IME, UI Automation, thu phóng khi chuyển màn hình. Việc lưu nhóm qua lần khởi động khác cần định danh ứng dụng bền vững, giao diện kiểm tra trước khi mở và cơ chế xử lý ứng dụng không còn cài đặt. Không lưu HWND để dùng lại sau khi khởi động lại máy.

## Bổ sung 0.5 · Thử GPU trong Bar

[Bar 0.5](11-bar-05.md) dùng chung bố cục, điều khiển và ngưỡng tương tác giữa GPU D3D11 và CPU Rust. Sáu shader xử lý cả trường khói, khúc xạ và ghép chữ. Đã đo đường CPU, Intel UHD và RTX trên cùng máy. Chọn GPU tạm thời cho Bar, giữ CPU dự phòng. Lab còn dùng kiến trúc riêng. Chưa thay đổi quyết định về Blood hay Hybrid.

Bar hiện gửi lệnh sắp xếp cửa sổ có hoàn tác, nhận phím tắt toàn cục khi bật, tính lại vùng làm việc theo màn hình và tạm ẩn trước ứng dụng toàn màn hình. Explorer vẫn chạy. Phần việc tiếp theo của bộ dựng là thử đưa khung thẳng sang compositor để bỏ lượt đọc DIB. Phải đo lại alpha, hit-test, độ trễ và ngân sách RAM trước khi chuyển. Vẫn cần thử UI Automation, IME, hai màn hình thật, pin và sử dụng dài hạn.

## Bổ sung 0.2 · Lựa chọn có thể đảo ngược

Cửa sổ Rust có hai chế độ dùng chung tiến trình. Lab chuyển điều khiển thành vận tốc, vận chuyển hạt theo bước cố định rồi chiếu sang trường độ sáng. Direct2D vẽ giao diện và DirectWrite vẽ chữ. WIC là đường mặc định để giữ bộ nhớ thấp trên máy đã đo. D3D11/DXGI vẫn dùng được cho ghép hình. Khi vào Bar, Lab trả lại bộ đệm dựng hình. Bar dùng trường hạt nhỏ riêng và DWM để xem cửa sổ. Một luồng riêng đọc phiên nhạc Windows. Phím tắt chỉ xử lý trong cửa sổ hiện hành. [Mô tả tương tác](06-khoi-va-thanh-aether.md) và [đo lường](07-do-luong-02.md).

Để so sánh vòng sau, đưa các bước vận chuyển và chiếu hạt sang Blood với cùng số hạt, lịch phát, hạt giống, luật biên, trạng thái ban đầu và chuỗi đầu vào. Hybrid nên truyền một lô mỗi bước, ghi rõ bên sở hữu bộ nhớ và kiểm tra chi phí sao chép. So sánh từng lõi trên cùng host trước khi triển khai cả ba cửa sổ có UI, phím, accessibility và workload giống nhau. Không dùng số đo shader 0.1 để suy ra hiệu năng của mã hạt 0.2. Tiếp đó mới xét UI Automation, DPI động, phục hồi thiết bị, bộ thử đa màn hình và tám giờ liên tục.

## Ranh giới và luồng cập nhật của bản 0.1

Hiện tại luồng Win32 nhận input, cập nhật Lab, nạp 16 số f32, vẽ trường khói, vẽ overlay rồi Present. Khi nghỉ, WaitMessage chặn đến thông điệp tiếp theo. Chưa đưa mã thử nghiệm vào Shell. Bản kế tiếp sẽ chia nhỏ theo các biên dưới đây.

| Khối | Hợp đồng | Điều kiểm tra |
|---|---|---|
| Lõi độc lập nền tảng | ID ổn định, state, lệnh, layout theo đơn vị logic, focus, quyền nhận input, token vật liệu, tick và replay. Không giữ HWND. | Cùng đầu vào cho cùng kết quả, test đảo chiều, lệnh không bị phát lại sau hủy. |
| Thành phần | Nguồn, nhánh, kết quả tìm kiếm, thanh tham số. Mỗi thành phần xuất hit region, vai trò accessibility, nhãn và lệnh độc lập hình ảnh. | Ánh xạ phím, pointer, screen reader về cùng command ID. |
| Kết xuất | Snapshot bất biến theo thế hệ. Backend dịch sang constant buffer, pass vật liệu, pass chữ/icon rồi compositor. ID tài nguyên chỉ hợp lệ trong device generation hiện tại. | Không chặn UI chờ readback trong sản phẩm. Thu hồi thế hệ cũ sau fence. Test alpha và nền sáng/tối. |
| Windows host | Win32, DPI, IME, UIA, DXGI, input capture, clipboard nếu bật. Một nơi sở hữu message pump và thiết bị. | Đổi màn hình khi kéo, rút màn hình, sleep/resume, reset device, thay scale, IME tiếng Việt. |
| Worker | Công việc có ID và deadline. Tra cứu, đọc file, decode trên hàng đợi giới hạn. Giữ kết quả mới nhất, bỏ kết quả quá thế hệ. | Cố tình làm chậm một provider để kiểm tra focus và kết quả đúng truy vấn. |
| Shell integration | Dịch lệnh ứng dụng sang API hệ thống. Giữ danh sách cửa sổ và workspace bên ngoài lõi đồ họa. Chỉ bật sau khi người dùng chủ động chọn. | Bản thử đầu cùng tồn tại với Explorer, giới hạn tác động tới game và cửa sổ toàn màn hình. |
| Cấu hình và phục hồi | Preset Lab cục bộ. Shell sẽ cần schema có phiên bản, ghi nguyên tử, bản tốt gần nhất, safe mode, nhật ký thay đổi trước khi can thiệp hệ thống. | Cố tình tắt host giữa thao tác và kiểm tra trạng thái gốc. Không phụ thuộc renderer để phục hồi. |
| Đo đạc | Event ID đi qua dispatch, update, GPU, Present và hiển thị. Mẫu thống kê được ghi theo lô. | So bản bật/tắt telemetry, ghi riêng khoảng khung và thời gian xử lý. |

### Ranh giới của từng phương án

1. **Rust** giữ phần lớn đường đã chạy. Bước đầu tách cấu hình hệ thống ra khỏi Lab, tách hit-test khỏi vẽ và thêm UIA. Chỉ chuyển sang render thread riêng khi thấy thời gian xử lý input bị chặn bởi Present.
2. **Blood** dựng cùng bảng điều khiển từ state/message/view trong pkg/ui. Thử pass vật liệu đầu tiên trước khi làm widget. Nếu cần fork backend, ghi số file và công sức merge ở lần nâng tag kế tiếp. Đối chiếu với gọi API đồ họa qua FFI tối thiểu.
3. **Hybrid** để Rust điều khiển host và render, Blood chịu trách nhiệm trọn một lô motion hoặc xử lý truy vấn có thể thay thế. Kiểm tra header, độ dài, alignment, mã phiên bản và lỗi runtime. Khi công việc cần chịu lỗi riêng, thử worker tách tiến trình thay DLL. Dùng giá trị đo chi phí và khả năng phục hồi để chọn biên.

## ADR

| Quyết định | Trạng thái | Lý do, đánh đổi và phép thử thay thế |
|---|---|---|
| 001 · Lab độc lập trước Shell | Đã áp dụng | Đo được mà không thay desktop. Phải thử lại ở workload Shell thật vì Lab có ít text và ít cửa sổ. |
| 002 · Rust và D3D11 cho Lab đầu | Tạm thời | Đường ngắn tới HWND và shader, có thể đo DirectWrite. So với wgpu/DX12 hoặc Composition khi cần đa nền tảng, alpha và đồng bộ nhiều lớp. |
| 003 · Cùng DLL đo cho cả ba driver | Đã áp dụng cho phép đo ngoài màn hình | Giữ shader, query và đồng bộ như nhau. Không thể suy ra framework UI thắng từ bài đo này. Lặp với cùng tác vụ trên UI độc lập. |
| 004 · Hybrid theo lô | Ưu tiên thử | Thời gian CPU bản theo lô gần hai bản thuần. Phải thử diện tích dữ liệu lớn, trap, rollback và chi phí phát hành hai runtime. |
| 005 · Công nghệ cho Shell | **Chưa quyết định** | Còn thiếu parity của ba UI, thử nghiệm dài, đa màn hình và nâng cấp toolchain. Nếu kết quả tương đương, chọn bản ít bộ phận cần duy trì hơn sau khi đo công sức tích hợp. |

## Kế hoạch kiểm thử thiết kế

| Bài | Cách chạy | Trạng thái |
|---|---|---|
| Static | Tắt motion, kiểm tra ba nhiệm vụ đổi mẫu, chỉnh tham số, hủy khi kéo. | [Ảnh](../results/static.png), có unit test. Chưa thử người dùng. |
| Motion | Bỏ tín hiệu màu chủ đạo, trộn thứ tự các demo cùng tác vụ, hỏi nguồn và đích. | Có phím G. Chưa đo nhận diện. |
| Usability | Dùng liên tục trong công việc thật 8 giờ, ghi mỏi mắt, lần tắt hiệu ứng, sai lệnh, thời gian tìm lại nội dung. | Chưa thực hiện. |
| Interruption | Hủy, đổi hướng, mất capture, nhả nhầm, đổi màn hình khi input dồn dập. | 1.000 chu kỳ state trong test, chưa đủ xác nhận toàn bộ Win32. |
| Performance | Chạy bài CPU, shader, cửa sổ, idle, pin, game fullscreen và thiết bị iGPU. | Đã đo phần đầu trên một máy. Chưa kiểm thử pin và game. |
| Identity | Cùng nội dung và typography trung tính. Trộn Aether, Fluent, Material và Liquid Glass, thử cả ảnh tĩnh và chuyển động đơn sắc, ghi ma trận nhầm lẫn. | Chưa thực hiện. |

## Lộ trình theo bằng chứng

* **Vòng 0 đã có** gồm app Rust, hai lõi CPU, hai cách gọi Hybrid, fixture đồ họa, ảnh chuẩn, phép đo Win32 và thử nghiệm UI upstream Blood.
* **Vòng 1** giảm vùng vẽ khi tương tác, thử scale động riêng cho vật liệu, giới hạn độ sâu hàng đợi và đo điện năng. Giữ chữ ở độ phân giải thật. Thêm focus đầy đủ, UIA và xử lý DPI khi di chuyển.
* **Vòng 2** dựng ba bản Lab ngang chức năng. Chốt chung trace, kích thước, cách hủy, cách chuyển focus, ảnh chuẩn và thao tác bàn phím trước khi so. Ghi giờ công, lỗi build và công nâng phiên bản.
* **Vòng 3** thử palette tìm kiếm và chuyển cửa sổ ở chế độ song song với desktop gốc. Chạy battery, soak, lỗi driver, mất thiết bị, Narrator, multi-monitor và nghiên cứu người dùng. Dừng mở rộng nếu không thể hoàn tác thay đổi hệ thống.
* **Vòng 4** review ADR 005. Chỉ tiến tới thay thành phần Shell khi có phương án phục hồi và lý do đo được cho việc thay thế.
