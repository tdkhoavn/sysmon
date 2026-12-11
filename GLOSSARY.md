# System Monitor

Ứng dụng desktop theo dõi tài nguyên phần cứng của chính máy đang chạy nó, cho một người dùng.

## Language

### Lưu trữ

**Drive**:
Một ổ lưu trữ vật lý (ví dụ `nvme0n1`, `sda`), có loại là SSD hoặc HDD và có thông lượng đọc/ghi riêng.
_Avoid_: Disk (mơ hồ), ổ cứng, device

**Volume**:
Một hệ thống tệp đã được mount (ví dụ `/`, `/home`), có dung lượng đã dùng và dung lượng còn trống. Một Volume có thể nằm trên một phần của Drive hoặc trải trên nhiều Drive.
_Avoid_: Partition, phân vùng, mount, disk

### Mạng

**Network Interface**:
Một card mạng của máy, vật lý (Ethernet, Wi‑Fi) hoặc VPN, có tốc độ tải xuống và tải lên riêng. Card loopback và card ảo của container/VM mặc định bị ẩn.
_Avoid_: NIC, adapter, card mạng, connection

### Nguồn và làm mát

**Battery Wear**:
Tỉ lệ giữa dung lượng pin hiện tại có thể sạc đầy và dung lượng thiết kế ban đầu của pin.
_Avoid_: Battery health, độ chai (khi viết code)

**Fan**:
Một quạt làm mát mà phần cứng cho phép đọc tốc độ quay (RPM).
_Avoid_: Cooler

### Số liệu

**Sample**:
Một lần đọc toàn bộ số liệu của máy tại một thời điểm.
_Avoid_: Snapshot, reading, tick

**Sampling Interval**:
Khoảng thời gian giữa hai Sample liên tiếp, do người dùng chọn.
_Avoid_: Refresh rate, polling rate

**History Window**:
Chuỗi các Sample gần nhất được giữ trong bộ nhớ để vẽ biểu đồ. Chuỗi này mất khi app đóng.
_Avoid_: History, log, timeline

**Unavailable**:
Trạng thái của một chỉ số mà phần cứng hoặc hệ điều hành không cho đọc. Đây là trạng thái bình thường, không phải lỗi.
_Avoid_: Error, N/A, unsupported

### Cảnh báo

**Alert Rule**:
Một điều kiện trên một chỉ số, gồm Threshold, Sustain Duration và Cooldown, do người dùng cấu hình.
_Avoid_: Trigger, watch

**Threshold**:
Giá trị mà khi chỉ số vượt qua thì được coi là bất thường.
_Avoid_: Limit, ngưỡng tối đa

**Sustain Duration**:
Khoảng thời gian chỉ số phải vượt Threshold liên tục thì một Alert Rule mới bắn.
_Avoid_: Delay, debounce

**Cooldown**:
Khoảng thời gian sau khi một Alert Rule đã bắn, trong đó rule đó không bắn lại.
_Avoid_: Snooze, mute

**Alert**:
Một lần Alert Rule bắn, thể hiện bằng một thông báo hệ thống và việc chỉ số được tô màu trong app.
_Avoid_: Warning, notification (thông báo chỉ là một cách thể hiện Alert)

### Tiến trình

**Process**:
Một chương trình đang chạy trên máy, có thể sắp xếp, tìm kiếm và kết thúc.
_Avoid_: Task, app, job

**Kill**:
Hành động kết thúc một Process, luôn cần người dùng xác nhận.
_Avoid_: End task, terminate, close
