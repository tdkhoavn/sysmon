# Cảnh báo chạy trong app, không chạy trong một daemon riêng

Cảnh báo chỉ hoạt động khi app đang chạy. Bấm đóng cửa sổ thì app thu nhỏ xuống khay hệ thống và vẫn tiếp tục lấy Sample, kiểm tra Alert Rule. Muốn thoát hẳn thì chọn "Thoát" trong menu khay. Không làm service hay daemon chạy nền vì như vậy phải cài riêng cho từng hệ điều hành (systemd, launchd, Windows Service) và cần kênh giao tiếp giữa daemon với giao diện. Hệ quả: khi người dùng đã thoát hẳn app thì không có cảnh báo, và lịch sử số liệu cũng không được lưu (History Window chỉ nằm trong bộ nhớ).
