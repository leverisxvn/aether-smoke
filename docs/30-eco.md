# Phiên web nhiều profile · 0.22

Trong **Ctrl+K**, tìm `ws: 1`, chọn bàn rồi nhấn Enter để khôi phục các profile đã liên kết. Khi cần lưu ngay, chọn bàn và nhấn **F8**. Dòng **Lưu Edge 2/4** cho biết Bar đang xử lý profile thứ hai trong bốn profile. Chờ thông báo lưu xong trước khi đóng trình duyệt.

**Esc** yêu cầu dừng phần việc còn lại. Profile đã nhận lệnh vẫn có thể ghi dữ liệu. Bar chờ phản hồi hoặc hết hạn trước khi chuyển sang lệnh mới. Bạn có thể lưu lại bằng F8. Các profile đã lưu thành công giữ nguyên dữ liệu.

Để cài mới, xem [liên kết profile](16-bar-10.md) và [cài Eco](26-sessions.md). Trong cây phát triển, chọn `dist/0.22.0/Aether Sessions Eco` và đăng ký Bridge với `-ReleaseDir dist/0.22.0`. Khi cập nhật, giữ nguyên thư mục tiện ích đã liên kết, sao chép bản Eco vào đó và tải lại trong từng profile. Gói ZIP đã giải nén dùng `dist/Aether Sessions Eco`.

## Cách điều phối

- Sau khi profile xác nhận dùng Eco, Bar theo dõi tên, kích thước và trạng thái khóa của tệp phiên. Dữ liệu URL và nhóm vẫn do tiện ích xử lý trong từng profile.
- Sau bốn giây yên hoặc 15 giây từ thay đổi đầu tiên được ghi nhận, profile đủ điều kiện lưu. Hàng đợi chọn hạn sớm nhất. Thời gian chờ thực tế còn phụ thuộc chu kỳ kiểm tra, tiến trình đang chạy và lệnh của người dùng.
- Khi có F8 hoặc khôi phục đang chờ, Eco nhường sau profile hiện tại. F8 thay các lượt lưu nền đang chờ của cùng profile. Bar chỉ phát lại một lần đối với Edge khi yêu cầu chưa được nhận.
- Vẫn có khoảng bỏ qua ghi trễ 3,5 giây sau xử lý để tránh vòng lặp do đổi tiêu điểm. Thay đổi trong khoảng này hoặc chưa được trình duyệt ghi ra tệp có thể không kích hoạt tự lưu. Dùng F8 nếu vừa sửa tab trước khi thoát.

## Kết quả trên bốn profile thử nghiệm

Hai profile Chrome, hai profile Edge, tổng cộng tám cửa sổ và 16 tab. [Nhật ký](../results/sessions022/eco/run.txt) ghi 20 lần đối chiếu theo profile. Mỗi lần kiểm tra URL gắn với đúng trình duyệt và profile, thứ tự và số lượng tab trùng, ghim, tắt tiếng, tab hiện hành, tên, màu và trạng thái thu gọn của nhóm.

| Thao tác | Đỉnh working set quan sát, MiB |
|---|---:|
| [Thao tác thông thường](../results/sessions022/eco/active.csv) | 46,85 |
| [Khôi phục khi đóng hẳn](../results/sessions022/eco/cold.csv) | 107,76 |
| [Tự lưu](../results/sessions022/eco/auto.csv) | 115,21 |
| [Mở lại từ bản tự lưu](../results/sessions022/eco/restart.csv) | 107,35 |
| [F8](../results/sessions022/eco/save.csv) | 114,25 |
| [Mở bù khi đang chạy](../results/sessions022/eco/warm.csv) | 112,33 |

[Phân tích cùng thời điểm](../results/sessions022/report.txt) cho thấy đỉnh tự lưu gồm Bar 46,87 MiB, Bridge 5,08 MiB và renderer 63,27 MiB, làm tròn độc lập. Bộ đo ghép PID với thời điểm tạo tiến trình để tránh cộng nhầm khi Windows dùng lại PID. Tối đa một renderer tiện ích được nhận diện ở mỗi mẫu. Riêng renderer đã vượt ngân sách 50 MB trong lần đo này.

Các mẫu hoạt động thường đo Bar khi không có trang tiện ích mở. Đợt xử lý phiên tính thêm Bridge và renderer tiện ích theo cùng mẫu. Loại trừ tiến trình giám sát Shell, tab web, lõi trình duyệt, GPU và bộ đo. Working set có thể tính trùng trang chia sẻ. Lấy mẫu có thể bỏ sót đỉnh ngắn. Trang thử dùng xung CPU 240 ms để nhận diện renderer và chờ thêm 420 ms lúc khôi phục. Không kết luận giảm đỉnh từ chênh lệch nhỏ giữa các lần chạy. Phép đo thực hiện trên bản thử hàng đợi trước khi bổ sung nhãn tiến độ và sửa khởi động lại theo dõi khi hủy giữa chừng.

## Kiểm tra tải và gián đoạn

- [F8 ưu tiên](../results/sessions022/priority/run.txt) · Một lượt Eco đã nhận lệnh, tiếp đến bốn lượt F8 và không có lượt trùng trong chín giây theo dõi. Loại số đo RAM của riêng pha F8 này vì cửa sổ lấy mẫu bao gồm cả Bridge tự lưu trước đó. Số đo F8 trong bảng đến từ lượt độc lập.
- [Edge tải cao](../results/sessions022/edge/run.txt) · Một profile bỏ qua yêu cầu đầu tiên, profile khác xử lý chậm sau khi nhận. Phản hồi cuối ở giây 58,73 cho cả bốn profile. Xác nhận mỗi trình duyệt mở tám tab mẫu.
- [Hủy trong khi Bridge đã nhận F8](../results/sessions022/cancel/run.txt) · Chỉ một profile hoàn thành lệnh thủ công trước khi hàng đợi dừng. Hai profile khác tiếp tục tự lưu trong khoảng giữa hai lệnh. Esc không tắt chế độ Eco. F8 tiếp theo xác nhận đủ bốn profile, không còn tệp yêu cầu hay phản hồi.
- [Kiểm thử Rust](../results/sessions022/rust.txt) · Bao gồm chỉ số tiến độ, hủy trước khi bắt đầu, gom thay đổi và thời hạn khi ghi liên tục.

## Tái lập

Chuẩn bị Python với Playwright và psutil. Dùng đường dẫn Chrome và Edge cục bộ trong hai biến dưới đây. Công cụ tạo desktop Win32 riêng, profile tạm, đăng ký Native Messaging tạm và chỉ kiểm thử các trang cục bộ. Chạy tuần tự.

~~~powershell
cargo build --release --locked --features cold-fixture
New-Item -ItemType Directory -Force out/cold
Copy-Item target/release/aether-lab.exe out/cold/fixture-bar.exe
Copy-Item target/release/aether-bridge.exe out/cold/aether-bridge.exe
cargo build --release --locked
$env:AETHER_SUITE = 'out/recheck022'
foreach ($mode in '--eco','--edge-load','--priority','--cancel') {
    python -X utf8 tools/isolated-multi.py $chrome $edge $mode
    if ($LASTEXITCODE) { throw $mode }
}
$env:AETHER_RESULTS = "$env:AETHER_SUITE/eco"
python tools/multi-report.py --eco --verify-suite
~~~
