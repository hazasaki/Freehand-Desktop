# Panel native từ 0.4

Dùng nút **Swarm** ở header, không cần mở file. Xem [cài đặt, model và effort](../README.vi.md#cửa-sổ-swarm-trong-chat). Phần dưới mô tả riêng Preview dự phòng của bản 0.3, không phải tab native.

## Preview của 0.3

Đối chiếu [Antigravity /swarm](https://antigravity.google/docs/swarm/): cuộc trò chuyện chính điều phối, worker có tên và brief, trao đổi được nhìn thấy trên một bảng chung, verifier kiểm tra kết quả. Google hiển thị Board/Members/Graph cạnh chat. Đây là phần tương ứng trong Freehand Tree, không phải plugin chính thức của Google.

Trong Freehand Web ở repo Git đã có commit: **“Dùng swarm: giao `api` sửa hợp đồng API, `test` kiểm tra trường hợp rỗng, `verifier` soát các nhánh. Mở bảng swarm ngay khi bắt đầu.”** Skill trả liên kết **Mở Swarm** lấy từ dòng `swarm-ui:`. Nhấn để mở ngăn Preview của chính cuộc trò chuyện; dùng nút đóng của ngăn để trở về. Có thể mở lại từ tin nhắn. Không cài server mới, không đổi origin hay quyền của Freehand. Không cần sửa bundle JS/Python trong gói Freehand.

- **Bảng tin**: tối đa 80 bài mới nhất, mới trước, có thời điểm UTC và chiều gửi. `@all` là bài chung; một bài gửi riêng địa chỉ vẫn công khai trong cùng run. Thứ tự dựa trên thời gian tệp và khóa phân xử khi trùng giờ. Chưa có read receipt. Không ghi transcript, token hay stdout/stderr vào UI.
- **Thành viên**: `@coordinator`, các định danh `@freehand-<tên nhiệm vụ đầy đủ>`, nhiệm vụ, quan hệ cha/con, trạng thái thực từ scheduler. ID duy nhất là `(run ID, handle)`. `pending` nghĩa là chưa được cấp lượt, không phải agent đang ngủ. Trạng thái là lần ghi cuối, không phải phép kiểm tra PID sau khi coordinator bị kill. `verifier/task.md` cấp cao nhất chạy sau các cây worker còn lại, kể cả khi có nhánh lỗi; verifier không tự gộp mã.
- **Sơ đồ**: cạnh phân công và cạnh người gửi → người nhận, đếm từ bài thực tế. Không giả lập hội thoại hay tiến độ theo thời gian.
- Khi run hoạt động, Rust kiểm tra thay đổi khoảng 2 giây/lần và xuất các trang bằng rename nguyên tử; Preview tải lại khoảng 3 giây/lần. **Tạm dừng** để đọc mà không bị tải lại. Khi run kết thúc, bảng giữ snapshot cuối. Chỉ những run mới có bảng; không công khai hồi tố tin nhắn của run cũ.

Điều phối viên của đúng phiên: `freehand-tree board RUN_ID` và `printf '%s\n' '...' | freehand-tree post RUN_ID @freehand-test`. Worker: `freehand-tree peers`, `freehand-tree board`, `freehand-tree inbox`, `printf '%s\n' '...' | freehand-tree send @all`. Worker được nhắc tự đọc bảng ở các mốc; gửi tin không tự đánh thức hoặc khôi phục tiến trình. Không triển khai auto-wake, monitor bằng model, đổi model, replay hay nút kill của Antigravity.

`src/board.rs` và `src/board.css` dựng HTML/CSS bằng Rust, kể cả navigation và chế độ tạm dừng, không có JavaScript ứng dụng. Mỗi run xuất vào thư mục con riêng mode 0700 trong `$FREEHAND_SESSION` (CLI ngoài Freehand: trong thư mục run). Không đặt các trang ở ngay cạnh transcript: grant Preview chỉ bao phủ thư mục tài liệu của run. Các thành viên dùng chung quyền tài khoản OS, không phải sandbox đối kháng.
