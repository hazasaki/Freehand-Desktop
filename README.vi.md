# Freehand Desktop · Hướng dẫn tiếng Việt

**[Tải Freehand Desktop cho Windows 11 x64 · Bản thử nghiệm](https://github.com/hazasaki/Freehand-Desktop/releases/download/v0.7.1-rc.1/Freehand-Desktop-Setup.exe)** · [Ghi chú và SHA-256](https://github.com/hazasaki/Freehand-Desktop/releases/tag/v0.7.1-rc.1)

1. Đợi công việc kết thúc và đóng Freehand Desktop cũ. Mở `Freehand-Desktop-Setup.exe` bằng tài khoản Windows thường → **Install**. Không cần gõ lệnh hay cài Rust, Node.js và Visual Studio.
2. Nếu máy còn thiếu WebView2, WSL 2, Ubuntu hay công cụ Ubuntu, xác nhận khi Setup hỏi. Nếu Windows cần khởi động lại, **mở lại chính file Setup** sau khi khởi động. Nếu Ubuntu hỏi, tự đặt tên và mật khẩu Linux (lúc gõ mật khẩu sẽ không hiện ký tự).
3. Nhấn **Finish** và đăng nhập hoặc cấu hình nhà cung cấp AI của bạn trong FreeHand. Không kèm tài khoản, API key hay quota.

Cần mạng và máy bật ảo hóa. File chưa ký số, Windows có thể cảnh báo nhà phát hành chưa xác định. Hãy đối chiếu SHA-256, không tắt bảo mật Windows. Đã thử trên máy có sẵn Ubuntu WSL 2, chưa thử từ Windows trắng. Gỡ ứng dụng trong **Settings → Apps → Installed apps** sẽ giữ lại Ubuntu, backend Linux, dự án và lịch sử chat.

## Dành cho người phát triển

[Build từ mã nguồn](README.md#build-from-source) · [Windows Desktop](desktop/README.md)

CLI Rust cho Linux/WSL để giao việc cho nhiều phiên Freehand trong cùng một repo. **Mỗi nhiệm vụ có một phiên, một workspace Jujutsu hoặc worktree Git riêng.** CLI không cần daemon hay MCP server. Panel native dùng adapter cài vào Freehand Web 0.1.5. Freehand có thể gọi tool qua Bash như người dùng terminal.

## 0.7 — Jujutsu mặc định cho workspace `.jj`

- Đã thử `jj 0.48.0` trên WSL. Repo mới: `jj git init --no-colocate` tại thư mục dự án, kiểm tra `jj status`, `jj diff`, chỉ khi muốn lưu toàn bộ `@` mới dùng `jj commit -m "Initial snapshot"`. Đặt `user.name`, `user.email` trong cấu hình jj nếu cần; tool không sửa danh tính.
- Repo Git cũ: mở thư mục gốc **đã tin cậy** trong hội thoại rảnh → **Git → … → Use Jujutsu…** → xác nhận. Chỉ nhận checkout chính sạch có commit. Giữ `.git`, nhánh và lịch sử; đây là `jj git init --colocate`, không phải xóa Git. Khi repo có cả hai, `.jj` được ưu tiên. Git thuần vẫn chạy như cũ. Không đồng nhất Git staging với `@`.
- **Jujutsu → Snapshot files** cập nhật bản nháp `@` từ file trên đĩa, không phải commit. Xem Diff, Log, Workspaces rồi Commit… nếu muốn chốt toàn bộ `@`. Giao diện đọc snapshot gần nhất. Dùng terminal `jj` cho bookmark, đồng bộ remote, undo và giải quyết xung đột. Dùng `freehand-tree doctor` để chọn server `Jujutsu=true`.
- `freehand-tree run` dùng commit ID của **`@-`**, không lấy bản nháp `@`. `jj workspace add` có thể ghi nhận bản nháp theo cơ chế tự snapshot của jj. Mỗi worker có workspace `fh-…` không tạo `.git` riêng. Không sửa ancestor/đổi tên workspace trong lượt chạy. Với worker có thay đổi, kiểm tra rồi `jj commit -m "summary"` để `@` trống. File quá lớn chưa được snapshot, xung đột hoặc kết quả ngoài cây commit được giao sẽ chặn bàn giao. `jj workspace list` liệt kê workspace; `jj diff --from <base> --to <result>` giúp duyệt thay đổi. Verifier dùng các head độc lập làm cha của snapshot tích hợp, không tự cập nhật bookmark hay đẩy remote.
- Kiểm thử: `cargo test --locked --offline`, `TEST_JJ=1 python3 tests/freehand_smoke.py "$(command -v freehand-tree)"`. Cài adapter yêu cầu `jj` trong PATH.

## 0.6 — Điều khiển Swarm

- **Board**: chọn người nhận ở chân panel để gửi thay mặt coordinator. `Read` nghĩa là tin đã được lấy bằng `inbox`, không phải đã xử lý. Worker dùng `freehand-tree sleep 20` rồi `inbox` để chờ phản hồi (1–300 giây). Chỉ tin có địa chỉ cụ thể đánh thức sớm, không phải broadcast, không khởi động lại worker đã thoát.
- **Members**: Pause/Resume/Stop chỉ cho worker đang chạy trong đúng hội thoại. Dòng lệnh tương ứng: `freehand-tree control RUN_ID TASK pause` (hoặc `resume`, `stop`). Pause dừng tiến trình Freehand, không đảm bảo dừng các lệnh đã tách session hoặc yêu cầu provider đang xử lý. Stop yêu cầu ngắt rồi mới buộc dừng nếu cần; nhánh và worktree được giữ. Cả Pause và Sleep vẫn giữ slot và tính thời gian. Usage chỉ nhận khi worker trả kết quả JSON; chi phí theo Freehand, không phải hóa đơn, thiếu giá/tokens hiển thị dấu gạch.
- **Graph**: kéo thanh thời gian, Play/Latest để xem tương tác; số liệu là các bài hiện có trong phần lịch sử hiển thị. **Settings**: đặt trần slot (chỉ hạ `--jobs`), thời gian tối đa mỗi worker, ngân sách token mềm và 0–3 vòng sửa. Mặc định 0 = tắt. Token tính input + output từ worker đã kết thúc; đạt trần hoặc thiếu usage sẽ chặn task kế tiếp nếu đã đặt ngân sách, không hủy request đang chạy. Giới hạn này không phải trần chi phí cứng. Không đặt số liệu phỏng đoán.
- Model và effort Light/Deep được chọn theo tên cuối của task (xem danh sách trong Settings), không dùng model ngoài danh sách người dùng đã cấu hình. Preset cụ thể trong chat được ưu tiên trước file task; nếu file đã chỉ định model thì không áp profile vai trò. Không đổi model giữa chừng.
- **Sửa tự động (mặc định tắt)**: chỉ khi verifier trả FAIL có bằng chứng và toàn bộ tiến trình đã hoàn thành sạch. Mỗi vòng tạo run mới từ commit tích hợp, chạy `repair` và `verifier`, cùng ngân sách còn lại. Không dùng với dự án chỉ đọc. Xem run cuối cùng; không bỏ qua kết quả failed/not_verified trước đó. Không tự merge.
- **Phục hồi thủ công**: kiểm tra worktree chưa commit và tiến trình tách rời trước. `freehand-tree retry RUN_ID` trong repo và phiên gốc tạo run mới với ngân sách mới, tái sử dụng commit hợp lệ, không tái sử dụng worktree dở hay phiên model. Coordinator còn giữ khóa thì bị từ chối. Nút **Draft recovery request** chỉ tạo bản nháp chat. Chỉ áp dụng cho run từ 0.6, không nâng cấp snapshot cũ.

## 0.5 — Media trong Freehand Web

Nhấn nút đính kèm bên trái ô chat, kéo thả hoặc dán tệp. Với cuộc trò chuyện mới, nếu được hỏi, chọn quyền tin cậy thư mục như bình thường. Có tiến độ, hủy khi đang tải và **Play** để xem/nghe. Bấm thẻ đính kèm trong tin nhắn đã gửi để phát lại. Nút xóa thẻ chỉ bỏ đính kèm, không xóa bản đã lưu. Mỗi lần tải thành công tạo một tệp riêng (tên ngẫu nhiên) trong `$FREEHAND_SESSION/media/`, bên ngoài repo. Không cần commit hoặc chép vào worktree. Không đưa nội dung nhị phân vào prompt: agent nhận đường dẫn cục bộ và cần công cụ phù hợp để phân tích. Trình duyệt quyết định codec nào phát được.

- Video: MP4, M4V, MOV, WebM, MKV, AVI, 3GP, OGV. Audio: MP3, M4A, WAV, FLAC, AAC, OGG, OGA, Opus, WebA.
- Tối đa 2 GiB/tệp, 4 upload đồng thời mỗi server. Kiểm tra dung lượng trống và chữ ký đầu file; đây không phải xác minh toàn bộ codec hay nội dung. File được giữ theo session; tự quản lý dung lượng đĩa. Desktop có đường dẫn cục bộ vẫn dùng cơ chế tham chiếu file sẵn có.
- Dùng `freehand-tree doctor` để đối chiếu cổng đang mở với `Swarm=true Media=true Controls=true`. Đây là phép kiểm tra bundle, không xác nhận tài khoản hay sức khỏe của provider. Tải lại trang của server cũ không đổi bundle.

## Nghiệm thu và heartbeat

Với Git thuần và task `verifier` cấp cao nhất: Rust tích hợp tạm các commit bằng `git merge-tree --write-tree` và `git commit-tree` (cần Git ≥2.38 và danh tính commit), chỉ trên worktree verifier. Không thay đổi nhánh gốc. Xung đột hoặc worker lỗi sẽ chặn verifier. Sau khi test, verifier dùng `printf '%s\n' 'lệnh và kết quả thực tế' | freehand-tree verdict pass` hoặc thay `pass` bằng `fail`. Ghi nhận bằng chứng gắn với commit; đây là báo cáo của verifier, không phải bằng chứng tự động rằng từng lệnh test đã chạy. Thiếu verdict hoặc FAIL trả mã khác 0. Không có verifier: `not_requested`, mã thoát phản ánh hoàn tất các worker. UI native hiển thị kết quả riêng với trạng thái tiến trình. Nếu không có heartbeat của điều phối quá 20 giây, hiển thị `Interrupted / stale`; không đồng nghĩa từng worker đã chết. Không tự retry.

Kiểm thử sau khi cài: `cargo test --locked --offline` và `~/.local/share/uv/tools/freehand-ai/bin/python tests/media_web.py` (chỉ dùng phiên tạm, không gọi model).

## Cửa sổ swarm trong chat

Bấm **Swarm** trên thanh tiêu đề chat hoặc chọn tab **Swarm** cùng hàng Files/Git. Không dùng iframe, không cần Markdown hay HTML Preview. Board hiển thị giao việc và tin nhắn (tìm theo nội dung/@agent); Graph vẽ mũi tên và phát lại đến bài được chọn. Native panel theo phiên đang mở, tự đọc lại mỗi 2,5 giây, giữ tối đa 512 sự kiện mới nhất cho feed/replay. Xem tài liệu [cơ chế swarm](docs/swarm-web.md).

**Model/effort theo task:** Settings → Task routing → tên đầy đủ (ví dụ `api/tests`), Model ID, Effort → **Save for next run**. Để trống cả hai và lưu để xóa preset. Trong kế hoạch, `worker.json` cạnh `task.md` cũng nhận `{"model":"your-model-id","effort":"high"}`. Ưu tiên theo từng trường: preset của phiên → file của task → default của Freehand headless. Chốt ở đầu run; GUI hiển thị cấu hình yêu cầu, không khẳng định mọi provider hỗ trợ mọi mức effort. Không đổi provider hay tài khoản.

**Cài adapter:** chạy `cargo install --locked --path .`, sau đó `python3 integration/install.py` trong WSL. Script dành cho bản cài Freehand 0.1.5 bằng uv, lưu backup trong `~/.local/state/freehand-tree-backups/`, không sửa hardlink cache của uv. Web host đọc bundle khi khởi động: mở `freehand web` mới, F5 trên server cũ không đủ. Sau khi nâng cấp Freehand phải kiểm tra tính tương thích trước khi cài lại. Rust sở hữu scheduler, xác thực cấu hình và dữ liệu session; adapter JS/Python nối DOM, sự kiện và HTTP của webapp hiện tại.

## Gọi swarm trong Freehand

Mở phiên Freehand trong repo có commit rồi nhắn: **“Dùng swarm: một agent rà soát API, một agent đọc test; hai bên trao đổi khi thấy hợp đồng chưa khớp và báo lại cho tôi.”** Skill người dùng `swarm` hướng dẫn agent điều phối chia việc, chạy các phiên và kiểm tra kết quả. CLI độc lập không cần sửa Freehand core hay thêm MCP server. Panel Web cần cài adapter. Để cài lại skill trên máy khác, từ thư mục tool chạy `install -Dm644 skills/swarm/SKILL.md "${FREEHAND_HOME:-$HOME/.freehand}/skills/swarm/SKILL.md"` sau khi kiểm tra đích chưa có tùy chỉnh. Dùng `freehand skills` để kiểm tra và mở phiên mới để nạp danh sách mới.

**Giao tiếp hai chiều, không đồng bộ:** từ worktree của mình, agent dùng `freehand-tree peers` để xem tên nhiệm vụ, gửi bằng `printf '%s\n' 'Đã chốt tên trường: user_id' | freehand-tree send api/tests`, đọc bằng `freehand-tree inbox`. Tên người gửi lấy từ worktree; tên người nhận phải nằm trong roster của cùng lần chạy. Tin lưu trong `inbox/` của người nhận ngoài Git, nên không làm bẩn commit. Từ 0.3, các tin có địa chỉ cũng xuất hiện trên bảng chung của run mới. Mỗi hộp thư giữ tối đa 64 tin × 4 KiB; đọc 8 tin mỗi trang, ví dụ `freehand-tree inbox 8` bắt đầu sau tin số 8. Đọc không xóa tin. Cần filesystem hỗ trợ hard link trong thư mục state. Đọc inbox tạo biên nhận; không đánh thức agent đã kết thúc. Hộp thư phân luồng công việc, không phải cơ chế bảo mật giữa các tiến trình cùng tài khoản.

## Chạy lần đầu

Cần Git, Rust/Cargo ≥ 1.89, util-linux (`setpriv`), `/bin/kill` để build và lệnh `freehand` trong `PATH` hỗ trợ `freehand --json -p -`. Dùng tài khoản/provider Freehand đã cấu hình. Repo đích cần có ít nhất một commit; nếu giao việc sửa mã thì cần cấu hình danh tính để Git commit.

```bash
# Trong thư mục chứa Cargo.toml của tool:
cargo install --locked --path .
TASKS="$PWD/examples/tasks"
freehand-tree plan "$TASKS"           # chỉ xem cây, không gọi model, không cần Git

# Sau khi cd vào checkout Git bạn muốn các agent làm việc:
freehand-tree run --jobs 2 "$TASKS"   # bắt đầu gọi provider; có thể tiêu quota/chi phí
```

Để gọi ngay trong Freehand, chỉ rõ repo đích và thư mục nhiệm vụ: “Trong repo này, chạy `freehand-tree plan /đường/dẫn/tasks`; nếu đúng cây tôi giao thì chạy `freehand-tree run --jobs 2 /đường/dẫn/tasks` và báo lại nhánh cần duyệt.” Tool không tự chia một yêu cầu mơ hồ thành nhiều nhiệm vụ.

## Cách chia việc

```text
examples/tasks/                commit gốc: HEAD khi bắt đầu run
├── api/task.md                ├─ api    → lập bản đồ mã nguồn
│   └── tests/task.md          │  └─ tests → đối chiếu bản đồ với các test
└── docs/task.md               └─ docs   → viết checklist thiết lập
```

`api` và `docs` có thể bắt đầu cùng lúc; `tests` lấy **commit kết thúc của `api`**, không cần chờ `docs`. Nên giao cho hai nhánh độc lập các đầu ra khác nhau. Mỗi `task.md` nêu mục tiêu, phạm vi tệp và cách kiểm tra. Chỉ dùng `task.md`, `worker.json` tùy chọn và các thư mục task con. Tên thư mục dùng `a-z`, `0-9`, `-` (tối đa 64 ký tự); mỗi tệp là UTF-8 không rỗng, tối đa 64 KiB. Tối đa 128 nhiệm vụ, 1–16 worker đồng thời, mặc định 2.

## Kiến trúc và hợp đồng bàn giao

| Phần | Trách nhiệm |
|---|---|
| `src/plan.rs` | Kiểm tra và nạp toàn bộ cây trước khi tạo nhánh; mỗi nút trừ gốc có đúng một cha nên không thể có chu trình. |
| `src/main.rs` | Chốt OID gốc một lần, quản lý số slot và trạng thái. Chỉ luồng điều phối sửa trạng thái; worker trả kết quả qua channel. |
| `src/worker.rs` | `git worktree add -b` từ OID được giao, rồi chạy `freehand --json -p -` với `cwd` là worktree đó. Truyền brief qua stdin, không nội suy vào shell. |

Trạng thái: `pending → running → done <OID>` hoặc `failed`; nếu cha thất bại thì nút chưa chạy thành `blocked`. Chỉ bàn giao khi tiến trình trả mã 0, đang ở đúng nhánh, worktree sạch (kể cả tệp chưa track, trừ tệp bị Git ignore) và HEAD là commit gốc được giao hoặc hậu duệ của nó. Việc chỉ đọc được phép không tạo commit. `done` không chứng minh agent giải đúng bài: cần duyệt diff và chạy test. Khi có lỗi, các cây độc lập chạy tiếp và CLI trả mã khác 0.

Những thay đổi chưa commit trong checkout ban đầu **không** được mang sang. Tool yêu cầu agent commit thay đổi có chủ đích; bản thân bộ điều phối không `git add`, không commit hộ, không merge, push, tự tin cậy thư mục mới hay tự xóa kết quả. Worktree tách file làm việc và index, **không phải sandbox quyền hạn**: agent vẫn có quyền của tài khoản chạy Freehand; Git refs, cấu hình, hook và tài nguyên ngoài repo có thể được dùng chung. Chỉ chạy brief và repo tin cậy. Freehand headless có thể bỏ qua hướng dẫn/skill của project nếu đường dẫn worktree chưa được trust; kiểm tra `activity.log`, không mặc định quyền trust được kế thừa.

## Theo dõi, duyệt và dọn dẹp

Dòng `run:` in đường dẫn tuyệt đối của lần chạy (mặc định `~/.local/state/freehand-tree/<id>`; có thể đặt `XDG_STATE_HOME` **ngoài repo**). `tasks.tsv` ánh xạ tên nhiệm vụ sang nhánh và thư mục. Mỗi thư mục nhiệm vụ có `status`; khi worker chạy có thêm `base`, `tree/`, `prompt.md`, `reply.md`, `activity.log`. Các tệp chứa nội dung công việc, không chia sẻ nguyên log nếu có dữ liệu riêng. Thư mục run trên Linux có mode `0700`.

```bash
# Điền đường dẫn từ dòng run: và chọn một dòng trong tasks.tsv
RUN=/duong/dan/tu-dong-run
cat "$RUN/tasks.tsv"
NODE="$RUN/000-api"
cat "$NODE/status"; tail -f "$NODE/activity.log"  # Ctrl+C để ngừng theo dõi
# Sau khi hoàn tất:
git -C "$NODE/tree" status --short --branch
git -C "$NODE/tree" diff "$(cat "$NODE/base")" HEAD
```

Để tích hợp, duyệt và test trên **nhánh tích hợp do bạn chọn**, rồi `git merge <nhánh-đã-duyệt>`. Nhánh con đã chứa lịch sử của cha; không cần áp commit cha lần hai. Nếu hai nhánh sửa cùng dòng, xử lý xung đột ở bước merge. Sau khi không còn cần checkout và đã lưu kết quả, dùng `git worktree remove "$NODE/tree"` rồi `git branch -d <nhánh-đã-gộp>`; đừng xóa thư mục run trước khi tháo các worktree. Nếu agent lỗi, các tệp chưa commit vẫn còn để cứu hoặc sửa tay.

Không tự phục hồi sau crash. Thiết lập timeout và dùng retry thủ công như mô tả ở trên. Khi ngắt cả lần chạy, `running` trên đĩa là trạng thái ghi lần cuối, không phải xác nhận tiến trình còn sống. Kiểm tra tiến trình và `git worktree list` trước khi chạy lại. Mỗi lần `run` tạo nhánh mới; `--jobs` giới hạn từng lần chạy, không giới hạn tổng chi phí.

## Kiểm tra lại

```bash
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline                       # Git thật, worker giả; cần Python 3 và Bash
cargo build --offline
python3 tests/freehand_smoke.py target/debug/freehand-tree
```

Smoke test cuối chạy **hai Freehand CLI thật** với HOME tạm và provider giả lập chỉ lắng nghe trên loopback. Provider đợi cả hai request đến rồi mới trả lời, và test đối chiếu cwd cùng nội dung trả lời của từng phiên. Hai phiên phải thấy skill trong context, gửi tin qua Bash thật và đọc đúng tin của nhau. Không dùng API key thật và không đánh giá chất lượng model.
