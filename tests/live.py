#!/usr/bin/env python3
"""Test thật trên màn hình đang MỞ KHOÁ (khoá thì macOS giấu mọi cửa sổ khỏi AX).
Chỉ đụng: TextEdit (tài liệu nháp, đóng không lưu), System Settings (mở/đóng hộp thoại, không đổi gì),
Slack + Chrome (chỉ đọc). Chạy: python3 tests/live.py [đường dẫn binary]"""
import json, os, re, subprocess, sys, time

BIN = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "../target/release/macpilot")
p = subprocess.Popen([BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
n = 0
def rpc(m, params=None):
    global n; n += 1
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": m, "params": params or {}}) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())
def tool(name, **a):
    r = rpc("tools/call", {"name": name, "arguments": a})["result"]
    return (not r.get("isError"), r["content"][0]["text"])
def ms(t): m = re.search(r"\((\d+) ms\)\s*$", t); return int(m.group(1)) if m else -1
def find(t, pat):
    m = re.search(r"(e\d+) " + pat, t); return m.group(1) if m else None
res = []
def check(name, ok, info=""):
    res.append((name, ok)); print(("✅" if ok else "❌"), name, ("— " + info) if info else "", flush=True)

rpc("initialize", {"protocolVersion": "2025-06-18"})

# 1. TextEdit: mở nền, tạo tài liệu qua menu (AX), điền/đọc/gõ, chụp riêng cửa sổ
subprocess.run(["osascript", "-e", 'tell application "TextEdit" to quit saving no'], capture_output=True); time.sleep(1)
front0 = subprocess.run(["osascript", "-e", 'tell application "System Events" to get name of first process whose frontmost is true'], capture_output=True, text=True).stdout.strip()
ok, t = tool("open", app="TextEdit"); check("open TextEdit dưới nền", ok, t.splitlines()[0])
time.sleep(1.5)
front1 = subprocess.run(["osascript", "-e", 'tell application "System Events" to get name of first process whose frontmost is true'], capture_output=True, text=True).stdout.strip()
check("open không giành focus", front0 == front1 or front1 != "TextEdit", f"{front0} → {front1}")
ok, t = tool("observe", app="TextEdit", menus=True, query="new")
new = find(t, r'MenuItem "New"'); check("tìm menu New", bool(new), new or t[:200])
ok, t = tool("act", app="TextEdit", steps=[{"do": "press", "id": new}, {"do": "wait_for", "text": "untitled", "ms": 4000}])
check("press New + wait_for cửa sổ", ok and "thấy" in t, t.splitlines()[1] if len(t.splitlines()) > 1 else t)
area = find(t, r"TextArea")
check("thấy TextArea trong cây mới cuối act", bool(area), area or "")
txt = "Xin chào 😀 macpilot"
ok, t = tool("act", app="TextEdit", steps=[{"do": "set", "id": area, "text": txt}])
check("set chữ (tiếng Việt + emoji) qua AX", ok and txt in t, t.splitlines()[0])
ok, t = tool("act", app="TextEdit", steps=[{"do": "focus", "id": area}, {"do": "key", "keys": "cmd+down"}, {"do": "type", "text": " + gõ theo pid ✓"}])
check("type gửi theo pid (không cướp chuột)", "gõ theo pid" in t, re.search(r"TextArea[^\n]*", t).group(0)[:120] if "TextArea" in t else t[:200])
clip0 = subprocess.run(["pbpaste"], capture_output=True).stdout
ok, t = tool("act", app="TextEdit", steps=[{"do": "key", "keys": "cmd+down"}, {"do": "paste", "id": area, "text": " | dán: Tiếng Việt có dấu"}])
check("paste qua clipboard", "dán: Tiếng Việt có dấu" in t, re.search(r"paste[^\n]*", t).group(0)[:110] if "paste" in t else t[:200])
check("clipboard của owner được trả lại", subprocess.run(["pbpaste"], capture_output=True).stdout == clip0)
ok, t = tool("shot", app="TextEdit"); path = t.splitlines()[0]
check("shot riêng cửa sổ", ok and os.path.exists(path) and "riêng cửa sổ" in t, t.splitlines()[1][:90] if ok else t)
subprocess.run(["osascript", "-e", 'tell application "TextEdit" to quit saving no'], capture_output=True)

# 2. System Settings › Spotlight: việc hôm trước mất 5 lượt chụp màn hình + click pixel
subprocess.run(["open", "-g", "x-apple.systempreferences:com.apple.Spotlight-Settings.extension"]); time.sleep(2.5)
t0 = time.time()
ok, t = tool("observe", app="System Settings", query="privacy")
btn = find(t, r'Button "Search Privacy'); check("tìm nút Search Privacy…", bool(btn), f"{btn} {ms(t)} ms")
ok, t = tool("act", app="System Settings", steps=[{"do": "press", "id": btn}, {"do": "wait_for", "text": "prevent spotlight", "ms": 4000}])
done = find(t, r'Button "Done"'); check("mở hộp thoại Privacy + thấy nút Done", bool(done), t.splitlines()[1][:100])
check("danh sách có .claude và Projects", ".claude" in t and "Projects" in t)
ok, t = tool("act", app="System Settings", steps=[{"do": "press", "id": done}, {"do": "sleep", "ms": 400}])
check("bấm Done đóng hộp thoại", "Prevent Spotlight" not in t, f"tổng {time.time()-t0:.1f} s cho 3 lượt")
ok, t = tool("observe", app="System Settings", query="general")
row = find(t, r'(Row|StaticText)[^\n]*"General"') or find(t, r'[A-Za-z]+ "General"')
check("thấy mục General ở sidebar", bool(row), row or t[:300])
subprocess.run(["osascript", "-e", 'tell application "System Settings" to quit'], capture_output=True)

# 3. Electron / Chromium: cờ bật cây web
for app in ["Slack", "Google Chrome"]:
    ok, t = tool("observe", app=app, max=5)
    m = re.search(r"· (\d+) phần tử", t); cnt = int(m.group(1)) if m else 0
    check(f"{app}: đọc được cây web", ok and cnt > 80, f"{cnt} phần tử, {ms(t)} ms")

# 4. Rào chống bot trên trình duyệt — dùng Safari (owner không dùng) để khỏi đụng tab Chrome của owner
html = "/tmp/macpilot-guard.html"
open(html, "w").write("<html><body><h1>Just a moment</h1><p>Please verify you are human</p><button>Continue</button></body></html>")
subprocess.run(["open", "-g", "-a", "Safari", html])
for _ in range(12):  # Safari dựng cây web trễ vài giây sau khi mở
    time.sleep(0.7); ok, t = tool("observe", app="Safari", query="continue")
    btn = find(t, r'Button "Continue"')
    if btn: break
check("thấy nút trên trang xác minh", bool(btn), btn or t[:200])
ok, t = tool("act", app="Safari", steps=[{"do": "press", "id": btn}] if btn else [{"do": "sleep", "ms": 10}])
check("gặp màn xác minh ⇒ ⏸ CHỜ NGƯỜI, không bấm", "CHỜ NGƯỜI" in t and "AXPress ok" not in t, t.splitlines()[0][:120])
subprocess.run(["osascript", "-e", 'tell application "Safari" to quit'], capture_output=True); time.sleep(1.5)
# tiktok.localhost trỏ về máy này: tên miền "hay khoá tài khoản" mà không đụng trang thật.
os.makedirs("/tmp/macpilot-www", exist_ok=True)
open("/tmp/macpilot-www/index.html", "w").write("<meta charset=utf-8><title>nhip</title><h1>Trang thường</h1><input id=q>")
srv = subprocess.Popen([sys.executable, "-m", "http.server", "48733", "--bind", "127.0.0.1", "-d", "/tmp/macpilot-www"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(1); took = {}
for host in ["127.0.0.1", "tiktok.localhost"]:
    subprocess.run(["open", "-g", "-a", "Safari", f"http://{host}:48733/"])
    for _ in range(10):
        time.sleep(0.7); ok, t = tool("observe", app="Safari")
        if "Trang thường" in t: break
    check(f"mở được trang {host}", "Trang thường" in t, "" if "Trang thường" in t else t[:200])
    t0 = time.time()
    ok, t = tool("act", app="Safari", steps=[{"do": "type", "text": ""}] * 6, observe=False)  # chữ rỗng: không gõ gì, chỉ đo nhịp
    took[host] = time.time() - t0; check(f"6 bước trên {host} không lỗi", ok and "❌" not in t, t.splitlines()[0])
    subprocess.run(["osascript", "-e", 'tell application "Safari" to quit'], capture_output=True); time.sleep(1.5)
srv.kill()
check("trang thường không bị giãn nhịp (6 bước < 2 s)", took["127.0.0.1"] < 2.0, f"{took['127.0.0.1']:.1f} s")
check("trang hay khoá tài khoản vẫn giãn nhịp (6 bước ≥ 2 s)", took["tiktok.localhost"] >= 2.0, f"{took['tiktok.localhost']:.1f} s")
subprocess.run(["osascript", "-e", 'tell application "Safari" to quit'], capture_output=True)

p.stdin.close(); p.wait()
bad = [k for k, v in res if not v]
print(f"\n{len(res)-len(bad)}/{len(res)} qua" + ("" if not bad else " — hỏng: " + "; ".join(bad)))
sys.exit(1 if bad else 0)
