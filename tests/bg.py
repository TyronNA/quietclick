#!/usr/bin/env python3
"""Thao tác nền trên app mẫu bg.m (không đụng app nào của owner, không giành focus). Cần màn mở khoá.
Chạy: python3 tests/bg.py [đường dẫn binary]"""
import json, os, re, signal, subprocess, sys, tempfile, time
ROOT = os.path.dirname(os.path.abspath(__file__)); BIN = sys.argv[1] if len(sys.argv) > 1 else ROOT + "/../target/release/quietclick"
tmp = tempfile.mkdtemp(); out = tmp + "/s.json"
subprocess.run(["clang", "-fobjc-arc", "-framework", "AppKit", ROOT + "/bg.m", "-o", tmp + "/bg"], check=True)
app = subprocess.Popen([tmp + "/bg", out]); mp = subprocess.Popen([BIN], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
A = str(app.pid); bad = 0
def tool(name, **a):
    mp.stdin.write(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": {"app": A, **a}}}) + "\n"); mp.stdin.flush()
    return json.loads(mp.stdout.readline())["result"]["content"][0]["text"]
def act(*steps): t = tool("act", steps=list(steps), observe=False); time.sleep(0.2); return t.replace("\n", " | ")
def st(): return json.load(open(out))
def check(name, ok, info=""):
    global bad; bad += not ok; print("✅" if ok else "❌", name, "—", info, flush=True)
def find(t, pat): m = re.search(r"(e\d+) " + pat, t); return m and m.group(1)
try:
    for _ in range(40):
        time.sleep(0.1)
        if os.path.exists(out): break
    for _ in range(20):
        time.sleep(0.3); t = tool("observe", menus=True)
        if 'TextField "message"' in t: break
    else: print("không thấy cửa sổ mẫu (màn khoá?):", t[:300]); sys.exit(2)
    r = act({"do": "type", "text": "bí mật"}); check("nhiều ô, chưa focus ⇒ từ chối gõ", "❌" in r and not st()["f1"] + st()["f2"], r)
    r = act({"do": "focus", "id": find(t, r'TextField "message"')}, {"do": "type", "text": "chào"}); check("focus rồi gõ vào đúng ô", st()["f2"] == "chào" and not st()["f1"], r)
    t = tool("observe"); rows = re.findall(r"(e\d+) (?:Row|TableRow)\S*", t)
    r = act({"do": "select", "id": rows[0]}); check("select dòng đầu", st()["sel"] == "a.txt", r)
    t = tool("observe"); rows = re.findall(r"(e\d+) (?:Row|TableRow)\S*", t); act({"do": "select", "id": rows[1]}); cell = find(t, r'\w+ (?:"[^"]*" )?\[c\.txt\]')
    app.send_signal(signal.SIGUSR1); time.sleep(0.3); was = st()["sel"]
    r = act({"do": "select", "id": rows[0]}); check("bảng đảo thứ tự ⇒ từ chối dòng cũ", "❌" in r and st()["sel"] == was, f"đang chọn {st()['sel']}: {r}")
    r = act({"do": "focus", "id": cell}); check("chữ trong dòng đã đổi ⇒ từ chối", bool(cell) and "❌" in r, f"{cell}: {r}")
    t = tool("observe"); lt = find(t, r'TextArea "longtext"'); y = st()["scroll"]
    r = act({"do": "scroll", "id": lt, "dy": 10}); y1 = st()["scroll"]; check("cuộn xuống ở nền", y1 > y + 50, f"{y} → {y1}: {r}")
    r = act({"do": "scroll", "id": lt, "dy": -5}); check("cuộn lên ở nền", 0 < st()["scroll"] < y1, f"{y1} → {st()['scroll']}: {r}")
    m = re.search(r'Window\S* "quietclick bg" @(-?\d+),(-?\d+) (\d+)x(\d+)', t); x0, y0, w, h = map(int, m.groups())
    r = act({"do": "click", "x": x0 + 120, "y": y0 + h - 70}); s = st(); check("click toạ độ vào vùng tự vẽ", s["clicks"] == 1 and abs(s["x"] - 100) < 2 and abs(s["y"] - 50) < 2, f"{s['clicks']} click tại {s['x']},{s['y']}: {r}")
    check("app mẫu không bị đưa lên trước", not st()["active"])
finally: app.kill(); mp.kill()
print("hỏng:", bad); sys.exit(bool(bad))
