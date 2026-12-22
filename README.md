# macpilot

MCP server (stdio, Rust) cho agent điều khiển app Mac qua cây Accessibility: đọc nút theo tên, bấm/gõ ở nền, nhiều bước một lượt,
không giành chuột hay bàn phím của người đang dùng máy.

Tool: `apps` · `open` · `observe` · `act` · `frame` · `stop_frame` · `shot`. Mô tả từng bước của `act` nằm trong `tools()` ở `src/main.rs`.

## Cài

```bash
cargo install --path . --force   # ~/.cargo/bin/macpilot; phiên agent đang mở giữ bản cũ
notifier/build.sh                # ~/Applications/macpilot-notify.app (thông báo "cần người"); thiếu thì lùi về osascript
```

Tiến trình cha (terminal, Dev Hub) cần quyền Accessibility, và Screen Recording cho `frame`/`shot`.
Thử tay: `macpilot observe Finder [chữ lọc]` · `macpilot act <app> '<steps json>'`.

## Bố cục

```
src/main.rs    MCP, các bước của act, đọc lại ô sau khi gõ
src/ax.rs      đọc cây AX, bấm/điền theo phần tử, URL trang web đang hiện
src/sky.*      gõ/bấm nền cho app Chromium/Electron qua API riêng của SkyLight
src/input.rs   phím/cuộn gửi theo pid hoặc toàn hệ thống
src/motion.rs  chuột: click, hover, drag
src/clip.rs    dán qua clipboard rồi trả lại nội dung cũ
src/guard.rs   nhịp chậm ở trang hay khoá tài khoản, dừng khi gặp captcha/xác minh
src/native.*   khung hình ScreenCaptureKit, chờ UI đổi (AXObserver)
src/win.rs     tìm id cửa sổ
notifier/      app thông báo, bấm vào thì mở app đang cần người
tests/         live.py (app thật, cần màn mở khoá; đóng TextEdit KHÔNG lưu), bench.py, resources.py,
               frame_memory.*, fixture.m (cửa sổ mẫu cho bench);
               bg.py + bg.m: thao tác nền trên app mẫu, không đụng app nào khác
```

## Hành vi cần biết

- **Nhịp:** chỉ trang trong `RISKY` (`src/guard.rs`), hoặc trang không đọc được URL, bị giãn ≥0,4 s/bước và ≤40 bước/phút.
- **Gõ nền vào trang web:** app Chromium/Electron không ở trước ⇒ đi đường SkyLight. Đó là API ẩn: macOS bỏ symbol thì tự về
  `CGEventPostToPid`, đường mà trang web ở nền lờ đi. Đã thử với Chrome; app Electron thật chưa thử.
- **Đọc lại:** `type`/`paste` so giá trị ô trước và sau. ⚠️ nghĩa là chữ có thể đã vào: observe trước, đừng gõ lại ngay.
- **Chưa rõ ô nào thì không gõ:** focus không ở ô chữ mà cửa sổ có từ 2 ô ⇒ `type`/`paste` bị từ chối; `force:true` để vẫn gõ.
- **Danh sách đổi thứ tự:** phần tử AX giữ nguyên, chỉ chữ đổi ⇒ dòng có chữ khác lúc `observe` bị từ chối.
- **Cuộn nền:** đặt giá trị thanh cuộn; trang web thì qua SkyLight. Sự kiện cuộn gửi theo pid không tới nơi.
- **Click toạ độ vào app AppKit ở nền** phải tạo qua NSEvent để mang số cửa sổ (`winClick`); CGEvent trần bị bỏ.
- **Xuống dòng** trên trang web được gõ thành Shift+Return để không gửi tin.

Kỹ thuật SkyLight theo [trycua/cua](https://github.com/trycua/cua) và
[Mars-CRM-Agent/OpenSkydive](https://github.com/Mars-CRM-Agent/OpenSkydive) (đều MIT).
