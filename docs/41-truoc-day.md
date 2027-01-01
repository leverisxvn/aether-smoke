# Từ 0.1 đến 0.31

Phần này từng nằm trong README. Nó mô tả thanh Bar, Aether Lab, gói Sessions và các bản trước 0.32. Các phím và lệnh bên trong Bar vẫn dùng được khi chạy Aether Lite. Số bản và đường dẫn là của thời điểm viết.

[Start, khay hệ thống, Alt+Tab và khói 3D trên GPU](35-vapor.md) · Giải nén Core, thoát phiên Aether cũ và chạy **Aether Desktop.cmd**. Dùng **Ctrl+Alt+F10** để trở về Windows. **Aether Quiet.cmd** dùng khói tĩnh khi ưu tiên tiết kiệm RAM.

[Shell 0.26 và phục hồi](34-shell.md) · Thoát phiên Aether cũ rồi chạy **Aether Desktop.cmd** trong Core để dùng Desktop thay thế trong phiên. **Ctrl+Alt+F10** trả lại taskbar Windows. Dùng Aether Lite.cmd nếu muốn chạy song song.

[Desktop, thanh cửa sổ và thùng rác 0.25](33-desktop.md) · Mở Aether Lite.cmd, chọn Aether Desktop trong menu khay hoặc dùng Ctrl+G khi Bar có focus. Trong Files, Ctrl+nhấp chọn nhóm, Delete đưa vào thùng rác, Ctrl+B xem thùng rác của thư mục, Ctrl+Z hoàn tác.

[Tệp, desktop và thanh tác vụ 0.24](32-files.md) · Bấm logo khói hoặc Ctrl+E trong Bar để duyệt thư mục. Ctrl+D mở Desktop, Ctrl+M thu gọn hoặc khôi phục cửa sổ. Ctrl+L mở Lab.

[Core 0.23 và tìm tệp](31-core.md) · Mặc định dùng **Aether Lite.cmd** trong gói Core. Sessions là gói riêng dành cho người cần lưu nhóm tab. Hướng dẫn về Bridge, Eco và F8 ở các bản trước chỉ áp dụng cho Sessions.

[Tự lưu nhiều profile 0.22](30-eco.md) · F8 ưu tiên lưu, Esc yêu cầu dừng. Bar hiển thị trình duyệt và thứ tự profile đang xử lý.

[Nhiều màn hình và desktop ảo 0.21](29-desktop.md) · Trong **Cửa sổ**, dùng Ctrl+Shift+← hoặc → để chuyển cửa sổ đã chọn sang màn hình khác. Ctrl+Z hoàn tác.

[Trợ năng Windows 0.20](28-access.md) · Dùng UI Automation để tìm kiếm, đổi tên bàn, bố trí cửa sổ và truy cập bộ trộn âm thanh.

[Nhập liệu tiếng Việt và đổi tên bàn 0.19](27-input.md) · Ctrl+K tìm kiếm, kéo chọn chữ hoặc Ctrl+A. F2 đổi tên bàn đang chọn.

[Tự lưu Eco và khôi phục Edge khi tải cao 0.18.1](26-sessions.md) · Gói ZIP có sẵn tiện ích tự lưu trong `dist/Aether Sessions Eco`. F8 lưu ngay trước khi đóng trình duyệt.

[Chụp vùng, che thông tin và thư viện ảnh 0.18](25-snip.md) · Ctrl+Shift+S và Ctrl+Shift+O trong Bar. Trong cây phát triển, dùng bản 0.24 ở `dist/0.27.0/Core`. Sau khi giải nén ZIP, dùng các liên kết bên dưới.

[Mở Lite](../dist/Aether%20Lite.cmd) · [Mở Shell có phục hồi](../dist/Aether%20Shell.exe) · [Hướng dẫn khay tệp, phím tắt và số đo](22-shell.md)

[Điều khiển nhanh và bộ trộn âm thanh 0.17](24-controls.md) · Ctrl+Q trong Bar hoặc chọn **Điều khiển** ở khay. Ctrl+Alt+Q khi bật phím toàn cục.

[Thanh ứng dụng ghim 0.16](23-shelf.md) · Mở **Cửa sổ**, bấm ghim trên thẻ. Kéo để đổi thứ tự, bấm phải để xem nhóm, Shift + chuột phải để bỏ ghim.

Chọn một chế độ. Lite dùng chung tiến trình với Bar. Shell có menu riêng để khởi động lại Bar khi bị treo. Cả hai chạy bên cạnh Explorer.

[Chế độ Eco, tự lưu và giảm đỉnh RAM 0.14](21-eco.md) · Chạy `pwsh -NoProfile -File tools/Session-Mode.ps1 Eco` rồi tải lại Aether Sessions trong từng profile. Thư mục tools/aether-tabs vẫn chọn Auto mặc định để giữ nguyên hành vi cho người dùng hiện tại.

[Chế độ tiết kiệm RAM và phím F8 lưu phiên web 0.13](20-manual.md) · Auto vẫn là mặc định. Dùng Manual nếu muốn lưu theo yêu cầu.

[Khôi phục nhiều profile Chrome và Edge cùng lúc, số đo RAM 0.12](19-multi.md) · Tải lại Aether Sessions trong từng profile sau khi cập nhật.

[Kiến trúc theo sự kiện và số đo RAM 0.11](18-events.md) · Cập nhật cả Bar, Bridge và tiện ích. Tải lại tiện ích sau khi thay tệp. Nếu chuyển thư mục, chạy lại tools/Register-Browser.ps1.

[Khởi động nguội Chrome và Edge, đo tổng RAM](17-cold.md) · Sau khi cập nhật, tải lại tiện ích Aether trong mỗi profile đã liên kết.

**[Thiết lập phiên Chrome/Edge và các phím tắt 0.10](16-bar-10.md)** · [Kết quả thử Chromium](../results/v10/browser.txt)

Bar chạy độc lập. Nếu muốn lưu phiên trình duyệt, tạo bàn trước, đăng ký cầu nối theo hướng dẫn và liên kết tiện ích trong từng profile. Tìm bàn bằng `ws: profile 2`. Ctrl+Shift+M đổi nguồn nhạc. Ctrl+Shift+P trong Ctrl+H lưu một đoạn qua nhiều phiên.

**[Cách dùng 0.9](15-bar-09.md)** · [Chọn tab Chrome và Edge](../tools/aether-tabs/) · [Tìm file](../results/v09/416.png) · [Điều khiển nhạc](../results/v09/670.png)

**Nội dung bàn.** Ctrl+F tìm file. Chọn một mục rồi nhấn Ctrl+1, Ctrl+2 hoặc Ctrl+3 để gắn vào bàn đã lưu. Có thể dùng Ctrl+H rồi Ctrl+V với file đã copy trong Explorer hoặc danh sách URL. Trong Ctrl+K tìm `ws: 1`, chọn bàn và nhấn Ctrl+I để xem nội dung. Delete gỡ liên kết. Shift+Enter trên kết quả bàn chỉ xếp lại cửa sổ. Ctrl+M kết nối trình phát nhạc.

**[Mở Aether Bar](../dist/Aether%20Bar.exe)** · [Video 37 giây](../results/v08/Aether-Bar.mp4) · [Cách dùng và kiểm thử 0.8](14-bar-08.md) · [Kết quả thử Windows](../results/v08/windows.txt) · [Aether Lab](../dist/Aether%20Lab.exe)

**Chọn bộ dựng.** Khi mở trực tiếp, Bar chạy Compact bằng Rust trên CPU, giữ chữ ở DPI gốc, khói 12 lớp, khúc xạ nền và vùng tương tác theo mật độ. Bản 0.7 đã bỏ giới hạn bộ nhớ Windows. Ngoài kết quả bàn, **Ctrl+I** cho biết bộ dựng hiện dùng. Dùng `--dcomp` để chọn DirectComposition với D3D11, hoặc chỉ định `--intel` hay `--nvidia`. `--secondary` mở ở màn hình phụ. `--cpu` dành cho phép đối chiếu bằng lưới đầy đủ. `--layered` dùng bộ tính GPU với đường xuất cũ.

**Bàn làm việc.** Mở **Ctrl+Tab**, chọn 1–6 cửa sổ bằng vòng tròn hoặc **Ctrl+Space** rồi bấm một ô số trống để lưu. Bấm lại để mở các ứng dụng còn thiếu và khôi phục vị trí. **Ctrl+G** xếp lưới ít nhất hai cửa sổ. **Ctrl+Shift+1/2/3** ghi đè bố cục. Bấm phải ô số để xóa bàn. **Ctrl+Z** hoàn tác vị trí và giữ nguyên các ứng dụng vừa mở.

**Tìm bàn và đổi tên.** **Ctrl+K**, gõ `ws: 1`, nhấn **F2** hoặc bút chì, gõ tên mới và nhấn Enter. Tìm lại bằng `ws: thiet ke` kể cả khi ứng dụng đã đóng. Enter mở và xếp, **Shift+Enter** chỉ xếp cửa sổ đang mở. **F5** làm mới danh sách. Bàn 0.7 vẫn dùng được. Để thêm khả năng mở ứng dụng, mở đủ cửa sổ cũ, tìm bàn rồi nhấn biểu tượng liên kết hoặc **Ctrl+S** một lần. Không cần xếp lại. Tệp nằm trong `%LOCALAPPDATA%\AetherSmoke\workspaces`.

**Tìm theo ngữ cảnh.** Mở **Ctrl+K** từ một cửa sổ thuộc bàn đã lưu. Gõ `here:` để xem bàn đó và các cửa sổ cùng nhóm. `ws: tai lieu` tìm nhóm có cửa sổ “Tài liệu”, `tb: codex` tìm thông báo, `app: vsc` tìm Visual Studio Code nếu có shortcut trong Start, `win: hop` lọc cửa sổ và `set: loa` mở kết quả cài đặt âm thanh. Gõ `> tam dung` hoặc `> tiep tuc` khi đang hẹn giờ. Tất cả chạy cục bộ. Dùng ↑ ↓ rồi Enter để thực hiện.

**Thông báo Windows.** Mở **Ctrl+N** hoặc bấm chuông, sau đó bấm biểu tượng Windows hoặc **Ctrl+W** để kết nối. Nếu Windows hỏi quyền, bạn quyết định ngay trong hộp thoại. Lặp lại thao tác để ngắt. Hộp giữ tối đa 32 mục trong phiên gồm thông báo Windows, hẹn giờ, [tín hiệu cục bộ](08-tin-hieu.md) và cửa sổ yêu cầu chú ý.

**Xử lý nhanh.** Gõ để lọc, **Ctrl+U** chỉ xem mục chưa đọc, **← →** đọc các trang dài. Enter thử mở ứng dụng nguồn. **Ctrl+S** nhắc sau 10 phút, **Ctrl+R** đánh dấu đã đọc trong Bar, **Ctrl+D** bật yên lặng. Delete chỉ ẩn trong Bar. **Ctrl+Z** hoàn tác lần ẩn hoặc hẹn nhắc gần nhất trong 30 giây. **Shift+Delete** xóa mục đã chọn khỏi Windows và không thể hoàn tác trong Bar.

**Sắp xếp cửa sổ** — Bấm biểu tượng hai cửa sổ hoặc nhấn **Ctrl+Tab**. Gõ tên để lọc. Bấm phần xem trước để chuyển ứng dụng. Bốn nút dưới mỗi cửa sổ lần lượt chia trái, phóng to, chia phải và thu nhỏ. Dùng **Ctrl+← ↑ → ↓** với mục đang chọn. Bấm mũi tên hoàn tác phía trên hoặc **Ctrl+Z** để lấy lại vị trí trước đó. Giữ tối đa 12 bước trong phiên. Với `--hotkeys`, gọi tìm kiếm bằng **Ctrl+Alt+Space** hoặc bảng cửa sổ bằng **Ctrl+Alt+W** tại màn hình có con trỏ.

**Khúc xạ nền** dùng vùng desktop ngay dưới cửa sổ Bar. Lấy mẫu trong RAM, không ghi hình xuống đĩa. Windows có thể loại Bar khỏi bản quay màn hình. Bấm biểu tượng hai vòng tròn cạnh pin hoặc **Ctrl+B** để chuyển sang chế độ chia sẻ và ngừng lấy mẫu. Dùng `--no-backdrop` để khởi động ở chế độ này.

**Thử ngay** — Rê vào giữa thanh. Giữ chuột, kéo lên dải thời gian và di ngang. Khi thấy “Thả để hẹn 36 phút”, thả chuột. Mật độ khói dồn về phút đã chọn, hàng nút hẹn giờ đổi thành đồng hồ và phần thời gian còn lại. Nhấp phải giữa thanh để tạm dừng hoặc tiếp tục. Kéo ngược về thanh trước khi thả để hủy. Khi có hạn mức AI, hàng này dành cho Codex và Claude. Ba nút hẹn nhanh và lệnh `hẹn 36` hoặc `hẹn 1 giờ 20 phút` trong ô tìm kiếm vẫn dùng được.

Hai tệp chạy cùng một bản dựng Rust. Tên tệp chọn màn hình mở đầu. Chỉ cần mở một tệp rồi đổi chế độ bên trong. Đây là bản thử độc lập, chưa ký số. Bar chạy song song với Explorer, không cài dịch vụ, thay taskbar hay đổi khởi động Windows. Phím tắt toàn cục chỉ đăng ký khi có `--hotkeys` và được giải phóng khi rời Bar. Bar thu gọn tự ẩn trước cửa sổ không viền phủ màn hình. Dùng `--always-show` để tắt hành vi này.

**Âm thanh.** Ở Compact, bấm nốt nhạc hoặc **Ctrl+M** để tìm phiên phát hiện tại và tiếp tục theo dõi đến khi rời Bar. Dùng `--media` để theo dõi từ lúc mở. DirectComposition tự kết nối. Bấm loa trong hàng nhạc để chuyển sang âm lượng. Kéo ngang để xem trước phần trăm, thả trên dải để áp dụng. Thả ra ngoài để hủy. Khi đang xem dải âm lượng, bấm loa để tắt hoặc bật tiếng. Dấu nhạc đưa bạn về trình phát.

**Đổi đơn vị** — Nhấn **Ctrl+K** rồi gõ `15,6 in sang cm`, `68°F to °C` hoặc `1 GiB -> MiB`. Nhấn Enter để sao chép. Cũng có thể dán vào Hôm nay rồi bấm nút sao chép. [Xem cách sử dụng và số đo](10-bar-04.md).

## Các thao tác khác

1. Mở **Aether Lab**. Kéo ngang qua cột khói rồi thả ở khoảng trống. Quan sát phần khói đã bị bẻ cong tiếp tục cuộn trong khi khói mới bay lên. Thử đảo hướng giữa chừng. Muốn đổi mẫu bằng chuột, thả trên nhánh Trầm hoặc Tơ.
2. Dùng **Space** để phát hoặc tạm dừng kịch bản bốn giây. Kéo vạch thời gian rồi thả để dựng lại trạng thái hạt. **F** dành toàn bộ vùng chính cho khói. **L** bật chạy liên tục khi Lab có focus. Mặc định Lab ngừng vẽ sau khoảng 15 giây không có thao tác, hoặc 5 giây ở chế độ tiết kiệm. Di chuột để đánh thức.
3. Dùng **Ctrl+K** trong Lab để mở thanh nổi ở chế độ tìm. Gõ `18% of 240` để tính, hoặc `timer 10s` rồi Enter để bắt đầu đếm. Esc xóa truy vấn trước, sau đó thu bảng.
4. Trên Bar, rê chuột lên giữa thanh để xem nhanh. Bấm để giữ. **Ctrl+Tab** chuyển cửa sổ, **Ctrl+K** tìm kiếm, **Ctrl+H** mở danh sách văn bản, **Ctrl+J** xem tín hiệu AI. Bấm biểu tượng khói hoặc **Ctrl+L** để về Lab. Dấu × cuối thanh thoát hẳn. Các phím chỉ hoạt động trong cửa sổ ứng dụng.
5. Ở Hôm nay, Ctrl+V dán văn bản. Mã số nhận diện được có nút sao chép và tự ẩn sau 30 giây. Bar chỉ truy cập clipboard khi bạn yêu cầu. Thông báo của Windows chỉ đồng bộ khi bạn bật kết nối. Không cần tài khoản để chạy bản thử. [Hướng dẫn cấp dữ liệu AI](08-tin-hieu.md).

## Điều chỉnh Lab

| Phím | Tác dụng |
|---|---|
| A / B | Trầm / Tơ, mỗi mẫu có bộ thông số riêng |
| Tab, mũi tên | Chọn và chỉnh thông số |
| S, R | Lưu cả hai mẫu vào `%LOCALAPPDATA%\AetherSmoke\lab-v2.txt`, hoặc đặt lại mẫu hiện tại trong bộ nhớ |
| I | Xem khoảng khung và RAM thường trú của tiến trình |
| E, Q | Chế độ tiết kiệm, đổi mức chi tiết khi chiếu hạt |
| M | Bật hoặc tắt chuyển động. Lab cũng đọc tùy chọn giảm chuyển động Windows khi mở |
| Esc | Hủy thao tác kéo hoặc ra khỏi chế độ tập trung |

[Đối chiếu Smooth/Oriel ở bản 0.2](06-khoi-va-thanh-aether.md) · [Kiến trúc và lộ trình](04-kien-truc-va-lo-trinh.md) · [Rust, Blood và Hybrid](01-danh-gia-cong-nghe.md) · [Bằng chứng giai đoạn 0.1](v01/INDEX.md)

## Dựng lại và kiểm tra

Dùng Rust MSVC x64, SDK Windows, PowerShell 7 và Python 3 cho bộ đo. Ứng dụng chỉ cần các DLL hệ thống. Cờ `--bar` mở thẳng thanh nổi với bất kỳ tên EXE nào. Ở đường DirectComposition, Bar dùng HLSL được biên dịch sẵn bằng `build.rs`, giữ chữ DirectWrite ở DPI gốc và gửi khung qua IDCompositionSurface. `--require-dcomp` buộc dùng DirectComposition. `--require-gpu` buộc phép đo dừng nếu thiếu thiết bị hoặc có lỗi GPU. Trong Lab, đường mặc định dùng Direct2D/WIC, cờ `--intel` hoặc `--nvidia` chuyển sang ghép hình DXGI nếu máy có adapter tương ứng. Mô phỏng hạt vẫn trên CPU ở cả ba đường này.

```powershell
cargo build --release --locked
cargo test --release --locked
cargo clippy --release --locked --all-targets -- -D warnings
& ".\target\release\aether-lab.exe" --bar
```

Sau khi dựng, sao chép bản vừa biên dịch sang hai tên trong `dist` để kiểm tra đúng hai điểm mở. Đóng cửa sổ đang chạy từ các tệp đó trước khi thay. Các phép đo mở cửa sổ thử rồi tự đóng. Chạy tuần tự.

```powershell
Copy-Item target/release/aether-lab.exe 'dist/Aether Bar.exe'
Copy-Item target/release/aether-lab.exe 'dist/Aether Lab.exe'
Copy-Item target/release/aether-shell.exe 'dist/Aether Shell.exe'
Copy-Item target/release/aether-bridge.exe dist/
cargo test --release --locked -- --include-ignored --nocapture --test-threads=1
python tools/workspace-test.py results/recheck/v08 --no-backdrop
python tools/bar-gestures.py
python tools/bar-preview.py
python tools/bar-preview.py --secondary
python tools/dock-test.py
python tools/switch-test.py
python tools/session-test.py results/recheck/v08
python tools/session-test.py results/recheck/v08/secondary --secondary
python tools/bar-visible.py results/recheck/v08
python tools/bar-visible.py results/recheck/v08/intel --intel --require-dcomp
python tools/window-test.py results/recheck/v08
python tools/bar-profile.py results/recheck/v08
python tools/bar-profile.py results/recheck/v08/secondary --secondary
python tools/bar-profile.py results/recheck/v08/media --media
python tools/bar-profile.py results/recheck/v08/intel --intel --require-dcomp
python tools/bar-profile.py results/recheck/v08/intel-repeat --intel --require-dcomp
python tools/bar-profile.py results/recheck/v08/nvidia --nvidia --require-dcomp
python tools/bar-profile.py results/recheck/v08/soak --bar-soak --intel --require-dcomp
python tools/bar-profile.py results/recheck/v08/compact-soak --bar-soak --secondary
python tools/verify-v07.py results/recheck/v08
pwsh -NoProfile -File tools/test-signals.ps1
```

Bộ kiểm tra đầy đủ ở trên dùng hai màn hình đang mở khóa, có Intel và GPU rời. Để so với một bản 0.6 đã lưu riêng, chạy `python tools/bar-compare.py "dist/v06/Aether Bar.exe" results/recheck/v08/compare` trước lệnh kiểm tra số đo. `dock-test.py` mở phiên Bar với hai phím tắt toàn cục tạm thời, gửi thông điệp vào chính cửa sổ đó rồi thoát. Bài thử toàn màn hình dùng một cửa sổ trong suốt. Từng lượt riêng có thể chạy trên máy chỉ có một GPU. Không chạy đồng thời các phép đo.

`python tools/record.py` cần FFmpeg hoặc imageio-ffmpeg. Lệnh này thay video Bar trong `results/v08` bằng các khung BGRA 800 × 520 xuất từ cùng bộ dựng của Bar qua `--stream-bar --compact`. Kịch bản, nền kiểm tra độ trong, pin, âm lượng, mã và hạn mức là dữ liệu mẫu. 60 khung/giây là tốc độ phát của video. Dùng CSV để đánh giá tốc độ ứng dụng.

Các tài liệu [Bar 0.7](13-bar-07.md), [Bar 0.6](12-bar-06.md), [Bar 0.5](11-bar-05.md), [Bar 0.4](10-bar-04.md), [Bar 0.3](09-aether-bar.md), [thiết kế 0.2](06-khoi-va-thanh-aether.md), [số đo 0.2](07-do-luong-02.md), [video Lab](../results/v02/Aether-Lab.mp4) và [video Bar cũ](../results/v02/Aether-Bar.mp4) được giữ để đối chiếu.
