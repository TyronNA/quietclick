"""Run with python3 tests/bench.py after cargo build --release. Only edits its own fixture."""
import base64, json, pathlib, re, statistics, subprocess, tempfile, time

root = pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    exe = tmp + "/PilotFixture"
    subprocess.run(["clang", "-fobjc-arc", "-framework", "AppKit", str(root/"tests/fixture.m"), "-o", exe], check=True)
    fixture = subprocess.Popen([exe])
    try:
        server = subprocess.Popen([root/"target/release/quietclick"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        def invoke(name, **args):
            start = time.perf_counter()
            req = dict(jsonrpc="2.0", id=1, method="tools/call",
                       params=dict(name=name, arguments=dict(app=str(fixture.pid), **args)))
            print(json.dumps(req), file=server.stdin, flush=True)
            result = json.loads(server.stdout.readline())["result"]
            elapsed = (time.perf_counter()-start)*1000
            return result.get("isError",False), result["content"], elapsed
        try:
            time.sleep(1)
            times = [invoke("act",steps=[])[2] for _ in range(5)]
            print("Empty act median ms", round(statistics.median(times),1))
            err, content, _ = invoke("observe")
            if err:
                print(content[0]["text"])
                err, content, _ = invoke("act",guard=True,steps=[dict(do="type",text="")])
                assert err and "Stopped before step" in content[0]["text"], content
                print("PASS guard stopped on unreadable UI")
                raise SystemExit("SKIP window benchmark (no AX window)")
            times = []
            for i in range(8):
                field = re.search(r"(e\d+) (?:AX)?TextField", content[0]["text"])
                assert field, content
                value = "trial-" + str(i)
                err, content, ms = invoke("act", steps=[dict(do="set",id=field[1],text=value)])
                assert not err and value in content[0]["text"], content
                times.append(ms)
            print("Set + observe median ms", round(statistics.median(times),1))
            times = []
            for _ in range(10):
                err, content, ms = invoke("frame")
                assert not err, content[0]["text"]
                assert base64.b64decode(content[1]["data"],validate=True).startswith(b"\xff\xd8")
                times.append(ms)
            print("Frame cold / warm median ms",round(times[0],1),round(statistics.median(times[1:]),1))
            assert not invoke("stop_frame")[0]
        finally:
            server.stdin.close()
            server.wait(timeout=5)
    finally:
        fixture.terminate()
        fixture.wait()
