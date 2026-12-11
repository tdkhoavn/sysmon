# Giám sát hệ thống (`sysmon`)

App desktop theo dõi CPU, RAM, GPU, ổ đĩa (Drive), phân vùng (Volume), mạng, pin, quạt và tiến trình của chính máy
đang chạy nó, có cảnh báo bằng thông báo hệ thống. Viết bằng Rust trên [NSH](https://nsh.dev). Chạy trên Linux,
macOS và Windows. Linux được hỗ trợ đầy đủ, hai nền tảng còn lại hiện được chỉ số nào thì hiện chỉ số đó
([ADR 0001](docs/adr/0001-cross-platform-linux-first.md)).

Thuật ngữ dùng trong code và tài liệu: [GLOSSARY.md](GLOSSARY.md).

## Cấu trúc

| Đường dẫn | Nội dung |
| --- | --- |
| [crates/sysmon-core/](crates/sysmon-core/) | Phần logic, không phụ thuộc giao diện: `Sample`, nguồn số liệu (`SystemSource` thật, `FakeSource` giả), History Window, Alert Rule, cài đặt, định dạng đơn vị, khởi động cùng hệ thống |
| [src/monitor.rs](src/monitor.rs) | Thread lấy số liệu → signal của NSH; đánh giá Alert Rule và gửi thông báo |
| [src/views/](src/views/) | Ba trang: Hiệu năng, Tiến trình, Cài đặt |
| [src/lib.rs](src/lib.rs) | `App` (máy thật), `DemoApp` (máy giả), cửa sổ và biểu tượng khay |
| [src/strings.rs](src/strings.rs) | Toàn bộ chữ tiếng Việt trên giao diện |
| [tests/ui.rs](tests/ui.rs) | Test giao diện chạy headless trên `DemoApp` |

## Cài đặt môi trường (Linux)

```sh
sudo apt install libgtk-4-dev libwebkitgtk-6.0-dev   # backend GTK 4 của NSH
```

## Cài đặt môi trường (Windows)

Cần Rust với toolchain MSVC (`rustup default stable-x86_64-pc-windows-msvc`) và Visual Studio Build Tools có
workload "Desktop development with C++". Các lệnh `cargo` bên dưới dùng được nguyên như trên Linux.

## Chạy và kiểm thử

```sh
cargo run                               # chạy app trên máy này
cargo run -- --hidden                   # chỉ hiện biểu tượng khay (cách app khởi động cùng hệ thống)
nsh run                                 # chạy với hot reload
cargo test --workspace                  # test logic (sysmon-core) và test giao diện headless (tests/ui.rs)
nsh test                                # thêm App.test.tsx, chạy trên số liệu thật của máy
cargo run -p sysmon-core --example dump # in một Sample của máy này ra terminal
nsh package --target linux              # đóng gói (hoặc macos, windows)
```

## Hành vi

- Số liệu được lấy theo Sampling Interval (mặc định 1 giây; chọn 0,5 / 1 / 2 / 5 giây). Biểu đồ hiện 60 giây gần
  nhất, chỉ giữ trong bộ nhớ.
- Cài đặt lưu ở `~/.config/sysmon/settings.toml` (trên macOS/Windows là thư mục cấu hình tương ứng).
- Đóng cửa sổ thì app thu nhỏ xuống khay và vẫn cảnh báo; chọn "Thoát" trong menu khay để thoát hẳn
  ([ADR 0002](docs/adr/0002-alerts-require-running-app.md)).
- Chỉ kết thúc được tiến trình của người dùng hiện tại, và luôn có hộp thoại xác nhận.

## Giấy phép

Phát hành theo MIT hoặc Apache-2.0, tuỳ bạn chọn ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
