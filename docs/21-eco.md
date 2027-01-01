# Aether Bar 0.14 · Eco

## Sử dụng

- Cập nhật cả Bar, Bridge và tiện ích. Nếu chuyển thư mục, đăng ký lại Bridge bằng `pwsh -NoProfile -File tools/Register-Browser.ps1`. [Hướng dẫn liên kết lần đầu](16-bar-10.md).
- Chạy `pwsh -NoProfile -File tools/Session-Mode.ps1 Eco` tại thư mục dự án rồi tải lại Aether Sessions trong từng profile. Lệnh sửa manifest của bản tiện ích dùng chung, giữ nguyên ID và bản lưu.
- Trong Ctrl+K, chọn bàn bằng `ws: 1`. Enter khôi phục các profile liên kết và bật theo dõi trong lần chạy hiện tại. F8 lưu ngay các profile đang sẵn sàng. Khi vừa tải lại tiện ích và muốn dùng các tab đang mở, chọn **Lưu hiện tại** trong tiện ích trước khi nhấn F8 trong Bar.
- Giữ Bar chạy. Đợi các thao tác lưu hoàn tất trước khi đóng trình duyệt. Nhấn F8 trước khi đóng nếu vừa thay đổi tab hoặc nhóm. Chuyển lại bằng tham số Auto hoặc Manual và tải lại tiện ích. Khi đổi chế độ, khởi động lại Bar để kết thúc đợt theo dõi cũ.

## Phạm vi

Eco dùng những trang tiện ích tồn tại ngắn hạn như Manual. Rust quan sát tên, kích thước và trạng thái khóa của tệp Session_ trong thư mục Sessions của từng profile đã kích hoạt. Không đọc nội dung tệp. Việc lưu URL, thông tin nhóm và cửa sổ diễn ra trong tiện ích của chính profile. Bridge trao đổi mã yêu cầu và trạng thái. Không có cấp quyền đọc nội dung trang web mới.

Cơ chế này phụ thuộc vào cách trình duyệt ghi phiên xuống đĩa. Nếu chỉ thay đổi một thuộc tính mà trình duyệt không ghi, nếu đóng trình duyệt trước khi ghi hoặc khi đang chờ gom thay đổi, bản lưu có thể chưa phản ánh thao tác cuối. Chế độ Auto vẫn theo dõi sự kiện tab trực tiếp. Giới hạn về URL, tab riêng tư, lịch sử, biểu mẫu và cookie giống [0.13](20-manual.md). Các cửa sổ nội bộ yêu cầu thu nhỏ, vẫn có thể hiện thoáng qua hoặc đổi tiêu điểm.

## Điều phối

Một lệnh mở toàn bộ bàn đưa các profile vào hàng đợi. Sau khi nhận phản hồi, Bar đợi thêm 260 ms để trang nội bộ thoát trước khi gọi profile tiếp theo. Cách này đánh đổi thời gian chờ với đỉnh RAM. Với Edge, tiện ích kiểm tra hai lần liên tiếp xem danh sách tab và nhóm đã ổn định trước khi khôi phục. Mỗi lượt chờ tối đa 16 giây. Nếu Edge chưa nhận yêu cầu mở, Bar thu hồi yêu cầu đó và thử lại một lần. Khi Bridge đã nhận, Bar tránh phát lại để hạn chế mở trùng.

Sau khi Bar nhận xác nhận Eco, luồng theo dõi kiểm tra khoảng mỗi giây. Nếu chưa thấy tệp bị khóa khi mới mở, luồng này chờ tối đa tám lần kiểm tra. Khi tên hoặc kích thước thay đổi, Bar chờ khoảng bốn giây yên trước khi lưu. Sau mỗi đợt, Bar bỏ qua 3,5 giây ghi trễ để tránh tự kích hoạt do thay đổi tiêu điểm của chính cửa sổ tiện ích. Thay đổi thật xảy ra đúng trong khoảng này cũng có thể bị bỏ qua. Khi không còn profile hoạt động, luồng nghỉ cho tới lệnh tiếp theo. Khi mất tín hiệu theo dõi, mở lại bàn hoặc nhấn F8 để đăng ký lại.

## Cách đo

Mỗi trình duyệt có hai profile tạm. Mỗi profile có hai cửa sổ, bốn tab với URL riêng theo profile, hai tab trùng URL, một tab ghim, tab đang chọn, tab tắt tiếng, tên nhóm, màu và trạng thái thu gọn. Sau khi mở nguội, bài thử điều hướng tab thứ tư trên mỗi profile, chuyển cửa sổ và tìm kiếm trong Bar. Bài thử đợi tự lưu, đóng cả hai trình duyệt, mở lại từ bản tự lưu, kiểm tra F8 rồi đóng một cửa sổ mỗi profile để thử mở bù.

Tổng working set gồm Bar, các Bridge bắt gặp và renderer tiện ích. Tổng này có thể đếm lặp các trang bộ nhớ dùng chung. Không tính trang web, lõi Chrome, Edge, tiến trình GPU hoặc công cụ đo. Bộ thử chỉ trên bản sao tiện ích tạm dùng một xung CPU 165 ms và gửi thông tin trang thử về máy cục bộ để nhận diện PID theo thời gian sống và CPU. Bản phân phối không có mã đo, quyền máy chủ thử hoặc cổng điều khiển. Các đỉnh là mẫu lớn nhất ghi nhận, có thể bỏ sót đỉnh ngắn. So sánh với [0.13](20-manual.md) chỉ mang tính tham khảo vì lần đó công cụ đo giữ cả bốn trang để nhận diện PID.

## Tái lập

Cần Rust MSVC, PowerShell 7, Python có Playwright và psutil, desktop Windows. Đổi đường dẫn EXE cho phù hợp từng máy.

~~~powershell
New-Item -ItemType Directory -Force out/cold
cargo build --release --locked --features cold-fixture
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
Copy-Item target/release/aether-bridge.exe out/cold/aether-bridge.exe
python -X utf8 tools/multi-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe" --eco
python tools/multi-report.py --eco
python -X utf8 tools/multi-browser.py "C:/Program Files/Google/Chrome/Application/chrome.exe" "C:/Program Files (x86)/Microsoft/EdgeCore/159.0.4402.78/msedge.exe" --edge-load
cargo build --release --locked
~~~

## Tải cao trên Edge

Trong lần đo chẩn đoán, tại thời điểm tiện ích xác nhận mở, Edge vẫn có thể chỉ hiển thị tệp phiên cũ không còn khóa. Theo dõi ngay một lần sẽ bỏ sót profile đó. Việc chờ thêm các lần kiểm tra đã khắc phục trường hợp này trên máy thử.

[Bài thử tải riêng](../results/edge-load/run.txt) tạo hai Web Worker chạy 3,5 giây trong từng trang thử Edge. Profile 2 bị trì hoãn ít nhất 9,2 giây trước bước ổn định. Với Profile 3, trang thử đóng trước khi nhận yêu cầu đầu tiên. Bar thử lại đúng một lần. Cả bốn profile được xác nhận, đủ 16 tab trên 8 cửa sổ. Mốc cuối là 44,92 giây kể từ lệnh, gồm thời gian chờ hết hạn được cố ý tạo ra. Đây là lỗi giả lập có kiểm soát, chưa đại diện cho mọi nguồn gây nghẽn CPU, ổ đĩa hay thiếu RAM trên máy thật. Kịch bản tải đánh giá tính đúng đắn, không dùng để đo RAM.

[Kiểm thử Rust](../results/eco/rust.txt) · [Auto](../results/eco/auto-test.txt) · [Manual](../results/eco/manual-test.txt)

## Kết quả Eco

Chrome 159.0.8154.113 và Edge 159.0.4402.78. Bài thử hoàn tất 20 phản hồi cho năm đợt trên bốn profile. Không có lần lưu bổ sung trong chín giây quan sát sau lần mở bù. Mỗi đợt có đủ bốn PID Bridge và bốn renderer được nhận diện, làm việc lần lượt.

| Tình huống | WS cao nhất quan sát (MiB) |
|---|---:|
| [Thao tác thông thường](../results/eco/active.csv) | 39,91 |
| [Khởi động nguội](../results/eco/cold.csv) | 99,52 |
| [Tự lưu](../results/eco/auto.csv) | 105,83 |
| [Mở lại từ bản tự lưu](../results/eco/restart.csv) | 101,43 |
| [F8](../results/eco/save.csv) | 105,46 |
| [Mở bù cửa sổ thiếu](../results/eco/warm.csv) | 105,75 |

Trung vị 12 mẫu khi thao tác là 39,62 MiB WS và 14,03 MiB USS. Lúc này không thấy trang hay worker Aether trong các trình duyệt. Bài thử tự lưu ghi nhận đủ bốn profile sau 11,04 giây kể từ lúc bắt đầu thay đổi. Khôi phục nguội mất 13,55 giây tới báo cáo cuối, mở bù mất 2,67 giây. Mục tiêu 30–50 MB chưa đạt trong những lúc thực thi lệnh lưu hay khôi phục.

[Nhật ký đầy đủ](../results/eco/run.txt)
