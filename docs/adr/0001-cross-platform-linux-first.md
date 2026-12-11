# Đa nền tảng, Linux được hỗ trợ đầy đủ, macOS/Windows ở mức "best effort"

App chạy trên Linux, macOS và Windows vì NSH lo phần giao diện cho cả ba. Riêng số liệu phần cứng thì không đồng đều: nhiệt độ, quạt và GPU trên Windows/macOS thường cần quyền admin, driver hoặc API riêng của hãng. Vì vậy Linux là nền tảng chuẩn, phải có đủ mọi chỉ số. Trên macOS/Windows, chỉ số nào không đọc được thì hiện "Không có dữ liệu", không coi đó là lỗi.

Phần dùng chung đọc qua crate `sysinfo` (CPU, RAM, Volume, mạng, tiến trình). Drive I/O, GPU và quạt nằm trong một module riêng cho từng nền tảng.

## Considered Options

- **Chỉ làm Linux**: đơn giản hơn, đọc thẳng `/proc` và `/sys`. Bị loại vì người dùng muốn có cả 3 nền tảng.
- **Đòi mọi chỉ số đều có trên cả 3 nền tảng**: bị loại, vì muốn vậy phải cài thêm driver hoặc chạy bằng quyền admin.
