# Môi trường đối chiếu

Bản Lab có thể build độc lập với Blood. Không cần cài compiler để mở file EXE. Máy thử dùng PowerShell 7.7, Python 3.14, Rust MSVC x64 1.100.0, Visual Studio 18 Community, Windows SDK 10.0.28000.0. Compiler DLL và EXE Blood dùng --release --opt 3. D3DCompile dùng mức tối ưu 3. HLSL gốc có SHA-256 `43e87fb34c5d8ce84c559f7de6d0cfd8fde5074e196fe6eb0be35aed4e90efce`.

## Công cụ cục bộ

| Đầu vào | SHA-256 của tệp tải | Vị trí sử dụng |
|---|---|---|
| [Blood Windows x86_64 v0.0.23](https://github.com/anomalyco/blood/releases/tag/v0.0.23) | `5db3eb5c56217271f373b0000e5e6f8943a2eb22bf043af9d9da8aa95a2869dc` | Giải nén ZIP vào `.research/kit` để có bin/blood.exe và share/blood. |
| [LLVM 22.1.8 win64](https://github.com/llvm/llvm-project/releases/tag/llvmorg-22.1.8) | `16e5709785fef73c854646241c4a92c5cd574318d1b33c63330dd7721903e55c` | Dùng 7-Zip trích bin/clang.exe, bin/lld-link.exe, bin/*.dll, lib/clang/* vào `.research/llvm`. |

Đã so SHA-256 trước khi giải nén. PATH và LIB trong các script chỉ dùng cho tiến trình build. Không thay PATH vĩnh viễn. Bản phân phối compiler và checkout không thuộc gói ứng dụng. Nếu dùng layout Build Tools khác, kiểm tra biến sdk và vs trong [script build](../tools/build-blood.ps1).

## Nguồn phát hành và nguồn phát triển

Để tạo checkout phục vụ kiểm tra mẫu Blood UI trong một thư mục trống, sau khi build các driver, dùng lệnh sau ở gốc dự án.

```powershell
git clone --depth 1 --branch v0.0.23 -c core.autocrlf=false -c core.eol=lf -c core.symlinks=false https://github.com/anomalyco/blood.git .research/release
git -C .research/release rev-parse HEAD
pwsh -NoProfile -File tools/check-blood-ui.ps1
```

Script kiểm tra commit, build ui.checklist.main, dò HWND theo tiêu đề và PID của tiến trình do chính nó khởi chạy, kiểm tra phản hồi và đóng cửa sổ đó. Máy đã dùng có sẵn checkout phát hành dưới dạng git worktree và bản dev riêng, không cần clone lại. Các đường dẫn nguồn Rust và Blood trong [tài liệu kỹ thuật](01-danh-gia-cong-nghe.md) có phiên bản gắn với lần đọc.

## Ghi chú về số đo

Các file JSON engine chứa PID và LUID GPU tạm thời tại thời điểm chạy. Không so sánh trực tiếp ID giữa hai lần khởi động. Process CPU, working set, engine 3D, thời gian GPU và khoảng cách khung mô tả các đại lượng khác nhau. Không suy ra điện năng, VRAM hoặc độ trễ tới photon từ chúng. Lần dò ban đầu không dùng để tính kết quả cuối. Lần profile thử dùng timer chung và cộng nhiều engine được thay bằng timer riêng và engine bận nhất. Dữ liệu cuối dùng bộ đo đã sửa.
