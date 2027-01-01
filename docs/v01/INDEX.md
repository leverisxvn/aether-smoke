# Hồ sơ giai đoạn 0.1

Bản này đối chiếu lõi Rust, Blood và Hybrid, kèm cửa sổ Rust đầu tiên dùng shader D3D11. Các số liệu và hình trong hồ sơ phản ánh đúng phiên bản đó. Dùng [gói 0.1 gốc](../../dist/Aether-Lab-0.1-Windows-x64.zip) để có mã nguồn, README và bộ đo cửa sổ tương ứng. [README hiện hành](../../README.md) hướng dẫn bản 0.2.

- [Đánh giá công nghệ](../01-danh-gia-cong-nghe.md)
- [Triết lý ban đầu và phương án tương tác](../02-thiet-ke-va-shell.md)
- [Bảng so sánh và phép thử](../03-ket-qua-benchmark.md)
- [Môi trường và phiên bản compiler](../05-moi-truong.md)
- [Shader đối chứng không đổi](../../tools/field-v01.hlsl)

Dữ liệu 0.1 trong results/final và results/window có thể kiểm lại từ gốc bằng `python tools/verify.py`. Không chạy bộ đo profile.py của 0.2 vào các thư mục này. Dùng mã và lệnh trong gói 0.1 để đo lại đúng cửa sổ cũ. Phương án Hybrid và Blood cho trường hạt mới cần được triển khai ở giai đoạn sau.
