//! quietclick — MCP server (stdio) cho agent điều khiển app Mac qua Accessibility: đọc nút theo tên,
//! bấm/điền không cướp chuột, nhiều bước một lượt. Ảnh chỉ khi app không có cây AX.
mod ax;
mod clip;
mod guard;
mod input;
mod win;
mod motion;
mod native;
mod sky;

use ax::{Node, Pt};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};
use std::process::Command;
use std::time::{Duration, Instant};

/// Ảnh chụp cây theo từng app: id eN chỉ đổi khi CHÍNH app đó được observe lại (tool observe, hoặc cây trả
/// về cuối act) — đọc app khác hay wait_for không làm lệch id đang cầm (lệch id = bấm nhầm nút).
struct State { snaps: HashMap<i32, Vec<Node>>, pace: HashMap<i32, VecDeque<Instant>> }

impl State { fn new() -> Self { State { snaps: HashMap::new(), pace: HashMap::new() } } }

struct App { pid: i32, name: String }

fn ps() -> Vec<(i32, String)> {
    let out = Command::new("/bin/ps").args(["-axo", "pid=,comm="]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    out.lines().filter_map(|l| { let (p, c) = l.trim().split_once(' ')?; Some((p.parse().ok()?, c.trim().to_string())) }).collect()
}

/// Tên bundle từ đường dẫn tiến trình chính: …/<Tên>.app/Contents/MacOS/<exe>. Helper (lồng .app) ⇒ None.
fn bundle_name(cmd: &str) -> Option<&str> {
    let i = cmd.find(".app/Contents/MacOS/")?;
    (cmd.matches(".app/").count() == 1).then(|| cmd[..i].rsplit('/').next()).flatten()
}

fn find_app(app: &str) -> Result<App, String> {
    let procs = ps();
    if let Ok(p) = app.parse::<i32>() {
        let name = procs.iter().find(|(q, _)| *q == p).map(|(_, c)| bundle_name(c).unwrap_or(c).to_string()).ok_or(format!("no process with pid {p}"))?;
        return Ok(App { pid: p, name });
    }
    let want = app.trim_end_matches(".app").to_lowercase();
    if let Some((p, c)) = procs.iter().find(|(_, c)| bundle_name(c).is_some_and(|b| b.to_lowercase() == want)) { return Ok(App { pid: *p, name: bundle_name(c).unwrap().into() }) }
    // App có tên tiến trình khác tên bundle hoặc không phải .app (vd binary trần).
    procs.iter().find(|(_, c)| c.rsplit('/').next().is_some_and(|e| e.to_lowercase() == want))
        .map(|(p, c)| App { pid: *p, name: bundle_name(c).unwrap_or(app).to_string() })
        .ok_or(format!("app is not running: {app} (use the open tool)"))
}

fn is_chromium(name: &str) -> bool {
    let n = name.to_lowercase();
    ["google chrome", "chromium", "microsoft edge", "brave browser", "arc", "vivaldi", "opera"].iter().any(|b| n.starts_with(b))
}

fn apps() -> String {
    let mut v: Vec<String> = ps().iter().filter_map(|(p, c)| Some(format!("{} {}", bundle_name(c)?, p))).collect();
    v.sort(); v.dedup(); v.join("\n")
}

fn collect(a: &App, menus: bool) -> Result<Vec<Node>, String> {
    if !unsafe { ax::AXIsProcessTrusted() } { return Err("the parent process (your terminal or MCP client) has no Accessibility permission — System Settings › Privacy & Security › Accessibility".into()) }
    let el = ax::app(a.pid);
    // Cờ vừa bật thì Chromium/Electron cần một nhịp để dựng cây web.
    if ax::enable_web_tree(a.pid, el.0, is_chromium(&a.name)) { std::thread::sleep(Duration::from_millis(500)) }
    // Không cửa sổ thì AXFocusedWindow có thể trả chính app ⇒ chỉ nhận cửa sổ/sheet thật.
    // Sheet (hộp thoại trượt ra) là thứ đang focus nhưng không nằm trong AXWindows.
    let is_win = |r: &ax::Ref| matches!(ax::text(r.0, "AXRole").as_deref(), Some("AXWindow" | "AXSheet"));
    let mut roots: Vec<ax::Ref> = vec![];
    // System Settings vừa mở sheet: AXWindows trả rỗng vài giây (đo 19/12) ⇒ thử lại tối đa ~3 s.
    for i in 0..10 {
        roots = ax::list(el.0, "AXWindows").into_iter().filter(is_win).collect();
        if roots.is_empty() { if let Some(w) = ax::elem(el.0, "AXFocusedWindow").filter(is_win) { roots.push(w) } }
        if !roots.is_empty() || menus || i == 9 { break }
        std::thread::sleep(Duration::from_millis(300));
    }
    if roots.is_empty() && !menus { return Err(format!("{} (pid {}) has no readable window (a locked screen hides every window, or the window was closed) — use open, or menus:true", a.name, a.pid)) }
    if menus { if let Some(m) = ax::elem(el.0, "AXMenuBar") { roots.push(m) } }
    let mut nodes = vec![];
    for r in &roots { nodes.extend(ax::walk(r.0, 4000)) }
    Ok(nodes)
}

fn hay(n: &Node) -> String { format!("{} {} {}", n.label, n.value, n.role).to_lowercase() }

fn render(a: &App, nodes: &[Node], query: Option<&str>, max: usize) -> String {
    let q = query.map(|q| q.to_lowercase());
    let mut lines = vec![]; let mut shown = 0;
    for (i, n) in nodes.iter().enumerate() {
        if let Some(q) = &q { if !hay(n).contains(q.as_str()) { continue } }
        if shown >= max { lines.push("… more — narrow with query or raise max".to_string()); break }
        let l = ax::line(i, n);
        lines.push(if q.is_some() { l.trim_start().to_string() } else { l }); shown += 1;
    }
    if lines.is_empty() { lines.push(format!("no element matches \"{}\"", query.unwrap_or(""))) }
    format!("{} pid {} · {} elements\n{}", a.name, a.pid, nodes.len(), lines.join("\n"))
}

fn observe(st: &mut State, app: &str, query: Option<&str>, max: usize, menus: bool) -> Result<String, String> {
    let a = find_app(app)?;
    let nodes = collect(&a, menus)?;
    let out = render(&a, &nodes, query, max);
    st.snaps.insert(a.pid, nodes);
    Ok(out)
}

fn parse_id(id: &Value) -> Result<usize, String> {
    let s = id.as_str().map(|s| s.trim().trim_start_matches('e').to_string()).or_else(|| id.as_u64().map(|n| n.to_string())).ok_or("missing id")?;
    s.parse().map_err(|_| format!("bad id: {s}"))
}

fn node<'a>(st: &'a State, pid: i32, id: &Value) -> Result<&'a Node, String> {
    let i = parse_id(id)?;
    let snap = st.snaps.get(&pid).ok_or("this app has not been observed yet — observe first to get ids")?;
    let n = snap.get(i).ok_or(format!("e{i} is not in the latest observe — observe again"))?;
    ax::validate(n)?;
    if matches!(n.role.as_str(), "AXRow" | "AXCell") {
        let old = ax::row_text(snap[i + 1..].iter().take_while(|m| m.depth > n.depth));
        let now = ax::row_text(ax::walk(n.el.0, 60).iter().skip(1));
        if old.is_some() && old != now { return Err(format!("this row was \"{}\" when observed and is now \"{}\" (the list changed) — nothing done, observe again", ax::cut(&old.unwrap(), 60), ax::cut(&now.unwrap_or_default(), 60))) }
    }
    Ok(n)
}

fn center(n: &Node) -> Option<Pt> { ax::frame(n.el.0).filter(|(_, s)| s.w > 0.0 && s.h > 0.0).map(|(p, s)| Pt { x: p.x + s.w / 2.0, y: p.y + s.h / 2.0 }) }

// User đang thao tác chính app này (≤1 s trước) ⇒ chờ user ngưng, tối đa 5 s — tránh gõ/bấm chen vào tay user.
fn yield_to_user(pid: i32) {
    let t = Instant::now();
    while input::user_idle_secs() < 1.0 && ax::frontmost_pid() == Some(pid) && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Kết quả AX action ⇒ câu trả lời; None = action không được hỗ trợ (được phép fallback sang click).
fn ax_result(what: &str, r: i32) -> Option<Result<String, String>> {
    match r {
        0 => Some(Ok(format!("{what} ok"))),
        // Nút mở hộp thoại/sheet thường bắt app chờ ⇒ AX hết giờ dù ĐÃ bấm. Bấm lại = bấm 2 lần trúng thứ dưới hộp thoại.
        ax::CANNOT_COMPLETE => Some(Ok(format!("{what}: the app did not answer in time (usually because a dialog just opened) — it may ALREADY be pressed, do not press again; check with observe/wait_for"))),
        ax::ACTION_UNSUPPORTED | -25205 | -25208 => None,
        _ => Some(Err(format!("{what} failed {r} {}", ax::err_name(r)))),
    }
}

/// Ô đang nhận chữ + giá trị đọc được lúc này (None: ô mật khẩu, canvas, app không khai AXValue).
fn typing_target(pid: i32) -> (Option<ax::Ref>, Option<String>) {
    let el = ax::elem(ax::app(pid).0, "AXFocusedUIElement");
    let v = el.as_ref().and_then(|e| field_value(e.0));
    (el, v)
}

fn field_value(e: ax::El) -> Option<String> {
    let editable = matches!(ax::text(e, "AXRole").as_deref(), Some("AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField"));
    // Ô trống trả chuỗi rỗng mà ax::text coi là None ⇒ vẫn là "đọc được, đang trống".
    (editable && ax::text(e, "AXSubrole").as_deref() != Some("AXSecureTextField")).then(|| ax::text(e, "AXValue").unwrap_or_default())
}

/// Focus không nằm ở ô chữ nào mà cửa sổ có nhiều ô ⇒ chữ có thể rơi vào khung chat của người khác. Lưới/canvas được phép:
/// bảng tính nhận phím ngay trên lưới.
fn refuse_unclear(pid: i32, el: Option<&ax::Ref>, force: bool) -> Result<(), String> {
    const EDIT: &[&str] = &["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];
    let role = el.and_then(|e| ax::text(e.0, "AXRole")).unwrap_or_default();
    if force || EDIT.contains(&role.as_str()) || ["AXTable", "AXOutline", "AXGrid", "AXCell", "AXLayoutArea", "AXLayoutItem", "AXImage"].contains(&role.as_str()) { return Ok(()) }
    let a = ax::app(pid);
    let Some(w) = ax::elem(a.0, "AXFocusedWindow").or_else(|| ax::elem(a.0, "AXMainWindow")).or_else(|| ax::list(a.0, "AXWindows").into_iter().next()) else { return Ok(()) };
    let n = ax::walk(w.0, 4000).iter().filter(|n| EDIT.contains(&n.role.as_str()) && n.enabled).count();
    if n < 2 { return Ok(()) }
    Err(format!("nothing typed: focus is on {}, and the window has {n} text fields so the target is unclear — focus the right field first (or force:true if you are sure)", if role.is_empty() { "nothing" } else { role.trim_start_matches("AX") }))
}

/// Đọc lại ô tới khi thấy chữ hoặc hết `ms`.
fn check_landed(el: ax::El, before: &str, text: &str, ms: u64) -> sky::Landed {
    let t = Instant::now();
    loop {
        let r = sky::landed(before, &field_value(el).unwrap_or_default(), text);
        if r == sky::Landed::Yes || t.elapsed() > Duration::from_millis(ms) { return r }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn report(pid: i32, what: &str, el: Option<&ax::Ref>, before: Option<&str>, text: &str) -> Result<String, String> {
    let (Some(el), Some(before)) = (el, before) else { return Ok(format!("{what} sent · this field cannot be read back, observe to check")) };
    if text.is_empty() { return Ok(format!("{what} ok · empty text")) }
    match check_landed(el.0, before, text, 900) {
        sky::Landed::Yes => Ok(format!("{what} ok · read back, text is in the field")),
        sky::Landed::Changed => Ok(format!("⚠️ {what}: the field changed but does not match the text exactly — observe before typing more, do not retype it all")),
        // Ô đang focus không phải ô đã đọc trước khi gõ ⇒ "không đổi" chẳng chứng minh gì; báo hỏng là agent gõ lại thành trùng.
        sky::Landed::No if !ax::elem(ax::app(pid).0, "AXFocusedUIElement").is_some_and(|f| ax::same(f.0, el.0)) =>
            Ok(format!("⚠️ {what} sent but focus moved to another field, cannot verify — observe first, do not retype yet")),
        // Gõ đè đúng nội dung cũ: giá trị y nguyên dù đã vào.
        sky::Landed::No if before.contains(text) => Ok(format!("⚠️ {what} sent; the field is unchanged and already contained this text — observe to check, do not retype yet")),
        sky::Landed::No => Err(format!("{what}: the text did NOT reach the field (unchanged) — focus the right field and retry, or use open front:true + global:true")),
    }
}

fn click_at(pid: i32, el: Option<ax::El>, p: Pt, g: bool, double: bool) -> Result<&'static str, String> {
    if !g { if let Some(k) = sky::Sky::begin(pid, el) { if k.click(p, double) { return Ok(" (background, SkyLight)") } } }
    if !g && sky::click_window(pid, el, p, double) { return Ok(" (background)") }
    motion::click(pid, p, g, double)?;
    Ok("")
}

fn step(st: &mut State, pid: i32, s: &Value) -> Result<String, String> {
    let g = s["global"].as_bool().unwrap_or(false);
    let what = s["do"].as_str().ok_or("missing do")?;

    match what {
        "press" | "select" => {
            let n = node(st, pid, &s["id"])?;
            let r = if what == "select" {
                ("AXSelected", ax::set_flag(n.el.0, "AXSelected", true))
            } else {
                let acts = ax::actions(n.el.0);
                let a = s["action"].as_str().map(String::from).unwrap_or_else(|| if acts.iter().any(|a| a == "AXPress") || !acts.iter().any(|a| a == "AXPick") { "AXPress".into() } else { "AXPick".into() });
                let r = ax::perform(n.el.0, &a); (if a == "AXPick" { "AXPick" } else if a == "AXPress" { "AXPress" } else { "action" }, r)
            };
            if let Some(res) = ax_result(r.0, r.1) { return res }
            // Phần tử không nhận action (vài control SwiftUI/web) ⇒ click vào tâm.
            let p = center(n).ok_or(format!("{} is not supported and the element has no position to click", r.0))?;
            click_at(pid, Some(n.el.0), p, g, false)?;
            Ok(format!("{} not supported → clicked the centre {:.0},{:.0}{}", r.0, p.x, p.y, if g { "" } else { " (sent to the pid; if nothing happens use global:true)" }))
        }
        "set" => {
            let n = node(st, pid, &s["id"])?;
            let v = s["text"].as_str().ok_or("missing text")?;
            let _ = ax::set_flag(n.el.0, "AXFocused", true);
            match ax::set_text(n.el.0, "AXValue", v) {
                // Giá trị đổi do chính mình: cập nhật để bước sau dùng lại id này không bị coi là "danh sách đã đổi".
                0 => { let i = parse_id(&s["id"])?; if let Some(n) = st.snaps.get_mut(&pid).and_then(|x| x.get_mut(i)) { if !n.secure { n.value = v.into() } } Ok("set ok".into()) } r => Err(format!("set failed {r} {} — try focus, then type", ax::err_name(r))) }
        }
        "focus" => { let n = node(st, pid, &s["id"])?; let r = ax::set_flag(n.el.0, "AXFocused", true);
            // Trang web đổi focus trễ: chưa chờ thì `type` ngay sau đó đọc lại nhầm ô cũ.
            let t = Instant::now();
            while r == 0 && t.elapsed() < Duration::from_millis(400) && !ax::elem(ax::app(pid).0, "AXFocusedUIElement").is_some_and(|f| ax::same(f.0, n.el.0)) { std::thread::sleep(Duration::from_millis(20)) }
            ax_result("focus", r).unwrap_or(Err(format!("focus {}", ax::err_name(r)))) }
        "action" => {
            let n = node(st, pid, &s["id"])?;
            let a = s["action"].as_str().ok_or("missing action")?;
            let r = ax::perform(n.el.0, a);
            ax_result(a, r).unwrap_or_else(|| Err(format!("{a} is not supported; available: {}", ax::actions(n.el.0).join(","))))
        }
        "key" => {
            let keys = s["keys"].as_str().ok_or("missing keys")?;
            let (f, c) = input::parse_combo(keys)?;
            if !g { if let Some(k) = sky::Sky::begin(pid, typing_target(pid).0.as_ref().map(|e| e.0)) { k.key(f, c); return Ok("key sent (background, SkyLight)".into()) } }
            input::key(pid, keys, g)?; Ok("key ok".into())
        }
        "type" => {
            let text = s["text"].as_str().ok_or("missing text")?;
            // Trang web báo focus trễ sau click ⇒ đợi một nhịp trước khi từ chối.
            let t = Instant::now();
            let (el, before) = loop {
                let (el, before) = typing_target(pid);
                match refuse_unclear(pid, el.as_ref(), s["force"].as_bool().unwrap_or(false)) {
                    Ok(()) => break (el, before),
                    Err(e) if t.elapsed() > Duration::from_millis(700) => return Err(e),
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            };
            match (!g).then(|| sky::Sky::begin(pid, el.as_ref().map(|e| e.0))).flatten() {
                Some(k) => k.text(text),
                // Trang web bỏ mọi chữ đứng sau '\n' trong cùng một event ⇒ tách dòng, xuống dòng bằng Shift+Return.
                None if sky::is_web_app(pid) => for (i, l) in text.split('\n').enumerate() {
                    if i > 0 { input::key(pid, "shift+return", g)? }
                    input::type_text(pid, l, g);
                },
                None => input::type_text(pid, text, g),
            }
            report(pid, "type", el.as_ref(), before.as_deref(), text)
        }
        "paste" => {
            let text = s["text"].as_str().ok_or("missing text")?;
            let a = ax::app(pid);
            let target = if !s["id"].is_null() { let n = node(st, pid, &s["id"])?; unsafe { core_foundation_sys::base::CFRetain(n.el.0) }; Some(ax::Ref(n.el.0)) } else { ax::elem(a.0, "AXFocusedUIElement") };
            if s["id"].is_null() { refuse_unclear(pid, target.as_ref(), s["force"].as_bool().unwrap_or(false))? }
            if let Some(t) = &target {
                let _ = ax::set_flag(t.0, "AXFocused", true);
                // Chèn tại con trỏ qua AX: chạy cả khi app ở dưới nền và KHÔNG đụng clipboard của owner.
                let before = field_value(t.0);
                let same = ax::text(t.0, "AXSelectedText").as_deref() == Some(text);
                if ax::set_text(t.0, "AXSelectedText", text) == 0 {
                    // Vài ô web trả OK mà không chèn gì ⇒ chỉ đi tiếp khi đọc lại thấy ô không đổi.
                    if same || before.as_deref().is_none_or(|b| check_landed(t.0, b, text, 500) != sky::Landed::No) { return Ok("paste ok · inserted at the cursor via AXSelectedText (clipboard untouched)".into()) }
                }
                if !g { if let Some(k) = sky::Sky::begin(pid, Some(t.0)) { k.text(text); return report(pid, "paste", Some(t), before.as_deref(), text) } }
            }
            clip::paste(text, || {
                // Mục Paste chỉ bật khi app đang active; bấm mục đang tắt thì AX vẫn trả OK mà không làm gì.
                if !g { if let Some(m) = ax::menu_item_by_cmd(a.0, "V").filter(|m| ax::flag(m.0, "AXEnabled") == Some(true)) {
                    if matches!(ax::perform(m.0, "AXPress"), 0 | ax::CANNOT_COMPLETE) { return Ok(()) }
                } }
                input::key(pid, "cmd+v", g)
            })
        }
        "click" | "hover" | "drag" => {
            if what != "click" && !g { return Err("hover/drag need global:true".into()) }
            let p = if !s["id"].is_null() { center(node(st, pid, &s["id"])?).ok_or("the element has no position")? } else { Pt { x: s["x"].as_f64().ok_or("missing x or id")?, y: s["y"].as_f64().ok_or("missing y")? } };
            if what == "hover" { motion::glide(pid, p)?; return Ok("hover ok".into()) }
            if what == "drag" {
                let end = Pt { x: s["to_x"].as_f64().ok_or("missing to_x")?, y: s["to_y"].as_f64().ok_or("missing to_y")? };
                motion::drag(pid, p, end)?;
                return Ok("drag ok".into())
            }
            let el = if s["id"].is_null() { None } else { Some(node(st, pid, &s["id"])?.el.0) };
            let via = click_at(pid, el, p, g, s["double"].as_bool().unwrap_or(false))?;
            Ok(format!("click {:.0},{:.0}{via}", p.x, p.y))
        }
        "scroll" => {
            let n = node(st, pid, &s["id"])?;
            if s["dy"].is_null() { let r = ax::perform(n.el.0, "AXScrollToVisible"); return ax_result("AXScrollToVisible", r).unwrap_or(Err("cannot scroll to this element — use dy".into())) }
            let p = center(n).ok_or("the element has no position")?;
            let dy = s["dy"].as_i64().unwrap_or(3).clamp(-200, 200) as i32;
            if g { input::scroll(pid, p, dy, g); return Ok("scroll ok".into()) }
            const LINE: i32 = 20;
            match ax::scroll_bar(n.el.0, (dy * LINE) as f64) {
                Some(true) => return Ok("scroll ok (scroll bar)".into()),
                Some(false) => return Ok(format!("already at the {} of the scroll area", if dy > 0 { "end" } else { "start" })),
                None => {}
            }
            // Phần tử có thể là chính vùng cuộn (đứng yên) ⇒ nhìn cả vài phần tử bên trong.
            let y = || ax::walk(n.el.0, 12).iter().map(|m| m.frame.map(|f| f.0.y as i64)).collect::<Vec<_>>();
            let y0 = y();
            let sent = sky::Sky::begin(pid, Some(n.el.0)).is_some_and(|k| k.scroll(p, dy * LINE));
            if !sent { input::scroll(pid, p, dy, g) }
            let t = Instant::now();
            while y() == y0 && t.elapsed() < Duration::from_millis(600) { std::thread::sleep(Duration::from_millis(30)) }
            Ok(if y() != y0 { "scroll ok · content moved".into() } else { "scroll sent, but could not confirm that the content moved (Chrome updates late, or the page ended) — observe before scrolling again".into() })
        }
        "sleep" => { std::thread::sleep(Duration::from_millis(s["ms"].as_u64().unwrap_or(300).min(10_000))); Ok("slept".into()) }
        "wait_for" => {
            let want = s["text"].as_str().ok_or("missing text")?.to_lowercase();
            let until = Instant::now() + Duration::from_millis(s["ms"].as_u64().unwrap_or(3000).min(20_000));
            let a = find_app(&pid.to_string())?;
            // Đọc vào bản tạm: KHÔNG thay ảnh chụp của app ⇒ id các bước sau vẫn trỏ đúng phần tử cũ.
            let watch = native::Watch::new(pid);
            loop {
                let tmp = collect(&a, false).unwrap_or_default();
                if let Some(n) = tmp.iter().find(|n| hay(n).contains(&want)) { return Ok(format!("found: {}", ax::line(0, n).trim_start().trim_start_matches("e0 "))) }
                if Instant::now() > until { return Err(format!("timed out, \"{want}\" did not appear")) }
                watch.wait(150);
            }
        }
        x => Err(format!("unknown do: {x}")),
    }
}

const INPUT: &[&str] = &["press", "select", "set", "focus", "action", "key", "type", "paste", "click", "hover", "drag", "scroll"];

/// Màn xác minh/chống bot đang hiện trong cây ⇒ thông báo cho người; trả câu dừng cho agent.
fn handoff(a: &App, nodes: &[Node]) -> Option<String> {
    let c = guard::challenge(nodes.iter().flat_map(|n| [n.label.as_str(), n.value.as_str()]))?;
    guard::notify("quietclick needs you", &format!("{}: \"{c}\" is on screen — please handle it, then tell the agent to continue", a.name), &a.name);
    Some(format!("⏸ WAITING FOR HUMAN: {} is showing a verification / anti-bot screen (\"{c}\"). The user has been notified. Do NOT click, sign in again or retry — wait until the user has handled it, then observe and continue.", a.name))
}

fn act(st: &mut State, app: &str, steps: &[Value], after: bool, guard_on: Option<bool>) -> Result<String, String> {
    let a = find_app(app)?;
    let browser = guard::is_browser(&a.name);
    // Chỉ dò mặc định trên trình duyệt: tin nhắn Slack/tài liệu hay chứa chữ "mã xác minh"… ⇒ dừng nhầm.
    let guard_on = guard_on.unwrap_or(browser);
    let mut log = vec![];

    if guard_on && !steps.iter().any(|s| s["do"].as_str().is_some_and(|d| INPUT.contains(&d))) {
        if let Some(h) = st.snaps.get(&a.pid).and_then(|n| handoff(&a,n)) { return Ok(h) }
    }
    for (i, s) in steps.iter().enumerate() {
        let is_input = s["do"].as_str().is_some_and(|d| INPUT.contains(&d));
        // Đọc lại mỗi bước: bước trước có thể vừa chuyển trang. Một lần đọc dùng cho cả xét nhịp lẫn dò màn xác minh.
        let mut tree = (is_input && (browser || guard_on)).then(|| collect(&a, false));
        let slow = browser && is_input && guard::risky(&tree.as_ref().and_then(|t| t.as_ref().ok()).map(|n| ax::page_urls(n)).unwrap_or_default());
        if slow {
            let h = st.pace.entry(a.pid).or_default();
            let w = guard::pace(h, Instant::now(), guard::GAP, guard::PER_MIN);
            if w > Duration::from_secs(20) { log.push(format!("{}. ⏸ {} actions/minute reached on {} — stopping to stay slow, call again in {} s", i + 1, guard::PER_MIN, a.name, w.as_secs())); break }
            // Ngủ xong thì cây đã cũ: màn xác minh có thể vừa hiện.
            if !w.is_zero() { std::thread::sleep(w); tree = None; }
        }
        if is_input {
            let t = Instant::now();
            yield_to_user(a.pid);
            if t.elapsed() > Duration::from_millis(100) { tree = None }
            if guard_on {
                match tree.take().unwrap_or_else(|| collect(&a, false)) {
                    Ok(nodes) if nodes.iter().any(|n| !n.role.is_empty() && n.role != "AXWindow") => {
                        if let Some(h) = handoff(&a, &nodes) { log.push(h); return Ok(log.join("\n")) }
                    }
                    result => {
                        let reason = result.err().unwrap_or_else(|| "empty AX tree".into());
                        log.push(format!("⏸ Stopped before step {} because the UI could not be checked: {reason}", i+1));
                        return Err(log.join("\n"))
                    }
                }
            }
            if s["global"] == true && ax::frontmost_pid() != Some(a.pid) {
                return Err(format!("{} is not frontmost, stopped before global step {}", a.name, i+1))
            }
            if slow { st.pace.entry(a.pid).or_default().push_back(Instant::now()); }
        }
        let next_id = steps.get(i+1).is_some_and(|n| !n["id"].is_null());
        let watch = (is_input && (next_id || (after && i+1 == steps.len())))
            .then(|| native::Watch::new(a.pid));
        match step(st, a.pid, s) {
            Ok(m) => log.push(format!("{}. {}", i + 1, m)),
            Err(e) => { log.push(format!("{}. ❌ {e} — stopped", i + 1)); break }
        }
        if let Some(w) = watch { w.wait(if next_id { 250 } else { 300 }); }
    }
    if after {
        log.push(String::new());
        match collect(&a, false) {
            Ok(nodes) => {
                if guard_on { if let Some(h) = handoff(&a, &nodes) { log.push(h) } }
                log.push(format!("(new ids)\n{}", render(&a, &nodes, None, 150)));
                st.snaps.insert(a.pid, nodes);
            }
            Err(e) => { st.snaps.remove(&a.pid); log.push(e) },
        }
    }
    Ok(log.join("\n"))
}

fn window(app: &str) -> Result<(App, (Pt, ax::Sz)), String> {
    let a = find_app(app)?;
    let el = ax::app(a.pid);
    let is_win = |r: &ax::Ref| ax::text(r.0, "AXRole").as_deref() == Some("AXWindow");
    let w = ax::elem(el.0, "AXFocusedWindow").filter(is_win).or_else(|| ax::list(el.0, "AXWindows").into_iter().find(is_win)).ok_or("no window (locked screen?)")?;
    let f = ax::frame(w.0).ok_or("the window has no position")?;
    Ok((a,f))
}

fn frame(app: &str) -> Result<Value,String> {
    if app.is_empty() { return Err("missing app".into()) }
    let (a,f) = window(app)?;
    let id = win::pick(&win::all(), a.pid, f).ok_or("could not identify the window")?;
    let data = native::frame(a.pid,id)?;
    Ok(json!({"content":[{"type":"text","text":format!("Window @{},{} {}x{} pt",f.0.x,f.0.y,f.1.w,f.1.h)},{"type":"image","mimeType":"image/jpeg","data":data}]}))
}

fn shot(app: &str) -> Result<String, String> {
    let (a,f) = window(app)?;
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let path = format!("/tmp/quietclick-{ts}.png");
    let (args, note) = match win::pick(&win::all(), a.pid, f) {
        Some(id) => (vec!["-x".to_string(), "-o".into(), format!("-l{id}"), path.clone()], "captured this window only (even if covered)".to_string()),
        None => (vec!["-x".to_string(), "-R".into(), format!("{},{},{},{}", f.0.x as i64, f.0.y as i64, f.1.w as i64, f.1.h as i64), path.clone()], "window id not found, so this is a screen REGION and may include windows on top".into()),
    };
    let ok = Command::new("/usr/sbin/screencapture").args(&args).status().map(|s| s.success()).unwrap_or(false);
    if !ok || !std::path::Path::new(&path).exists() { return Err("screencapture failed (Screen Recording permission?)".into()) }
    Ok(format!("{path}\n{note}. On a 2x Retina display: screen position = image position / 2 + ({}, {})", f.0.x as i64, f.0.y as i64))
}

fn open(app: &str, front: bool) -> Result<String, String> {
    if let Ok(a) = find_app(app) {
        if !front { return Ok(format!("{} is already running (pid {}) — left in the background to keep the user's focus; front:true to raise it", a.name, a.pid)) }
        Command::new("/usr/bin/open").args(["-a", app]).status().map_err(|e| e.to_string())?;
        return Ok(format!("{} brought to the front", a.name));
    }
    // -g: mở dưới nền, user đang gõ ở app khác không bị cướp focus.
    let mut args = vec!["-a", app]; if !front { args.insert(0, "-g") }
    let st = Command::new("/usr/bin/open").args(&args).status().map_err(|e| e.to_string())?;
    if !st.success() { return Err(format!("open -a {app} failed (wrong app name?)")) }
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(15) {
        if let Ok(a) = find_app(app) { std::thread::sleep(Duration::from_millis(600)); return Ok(format!("{} pid {}", a.name, a.pid)) }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err(format!("{app} took longer than 15 s to open"))
}

fn tools() -> Value {
    json!([
      {"name":"apps","description":"List running GUI apps (name + pid).","inputSchema":{"type":"object","properties":{}}},
      {"name":"open","description":"Open an app in the background (does not take focus). front:true = bring it to the front.","inputSchema":{"type":"object","properties":{"app":{"type":"string"},"front":{"type":"boolean","default":false}},"required":["app"]}},
      {"name":"observe","description":"Read the Accessibility tree of an app's windows, one line each: `eN Role \"label\" [value] @x,y wxh`. The eN ids of an app stay valid until that app is observed again (or act returns a new tree). query = filter by text. Never moves the mouse. On a locked screen macOS hides every window.","inputSchema":{"type":"object","properties":{"app":{"type":"string","description":"app name (System Settings, Finder…) or pid"},"query":{"type":"string"},"max":{"type":"integer","default":300},"menus":{"type":"boolean","default":false,"description":"include the app's menu bar"}},"required":["app"]}},
      {"name":"act","description":"Run several steps in one call, then return the new tree (new ids). Steps: {do:'press',id} press a button/checkbox/menu item · {do:'select',id} select a sidebar/table row · {do:'set',id,text} fill a field · {do:'focus',id} · {do:'action',id,action:'AXShowMenu'} · {do:'key',keys:'cmd+shift+g'} · {do:'type',text} · {do:'paste',text,id?} insert text at the cursor (AXSelectedText, works in the background, clipboard untouched; if the app does not support it, pastes through the clipboard and restores the old content) · {do:'click',id|x,y,double?} · {do:'hover',id|x,y,global:true} · {do:'drag',id|x,y,to_x,to_y,global:true} · {do:'scroll',id,dy?} (dy lines, >0 = down; without dy = scroll the element into view; works in the background) · {do:'wait_for',text,ms} · {do:'sleep',ms}. Ids in act come from the latest observe; if the UI replaced the element you get InvalidUIElement, so observe again. Keys and clicks go straight to the app; global:true = move the real mouse or send system-wide keys (the app must be frontmost). Browsers: on sites that often lock accounts (Facebook, TikTok, Google…), or when the URL cannot be read, steps are slowed down (≥0.4 s/step, ≤40 steps/minute); other pages run at full speed. A captcha / verification / sign-in-again screen returns '⏸ WAITING FOR HUMAN' and notifies the user: do NOT get around it or sign in again, wait for the user. type/paste are refused when no field has focus and the window has several (force:true = type anyway). guard:true/false turns the verification check on/off for other apps.","inputSchema":{"type":"object","properties":{"app":{"type":"string"},"steps":{"type":"array","items":{"type":"object"}},"observe":{"type":"boolean","default":true},"guard":{"type":"boolean","description":"check for verification screens; on by default for browsers"}},"required":["app","steps"]}},
      {"name":"frame","description":"Latest JPEG of one window from ScreenCaptureKit. Up to 30 fps kept in RAM, one image per call, stops by itself after 10 seconds without a call.","inputSchema":{"type":"object","properties":{"app":{"type":"string"}},"required":["app"]}},
      {"name":"stop_frame","description":"Stop capturing now.","inputSchema":{"type":"object","properties":{}}},
      {"name":"shot","description":"Capture the app's focused window (even if covered) to a PNG file and return its path. Only for when the AX tree is empty or incomplete (games, canvas).","inputSchema":{"type":"object","properties":{"app":{"type":"string"}},"required":["app"]}}
    ])
}

fn call(st: &mut State, name: &str, a: &Value) -> Result<String, String> {
    let app = a["app"].as_str().unwrap_or("");
    if name == "stop_frame" { native::stop(); return Ok("stopped".into()) }
    if app.is_empty() && name != "apps" { return Err("missing app".into()) }
    let t = Instant::now();
    let r = match name {
        "apps" => Ok(apps()),
        "open" => open(app, a["front"].as_bool().unwrap_or(false)),
        "observe" => observe(st, app, a["query"].as_str(), a["max"].as_u64().unwrap_or(300) as usize, a["menus"].as_bool().unwrap_or(false)),
        "act" => act(st, app, a["steps"].as_array().map(|v| v.as_slice()).unwrap_or(&[]), a["observe"].as_bool().unwrap_or(true), a["guard"].as_bool()),
        "shot" => shot(app),
        x => Err(format!("unknown tool: {x}")),
    };
    r.map(|s| format!("{s}\n({} ms)", t.elapsed().as_millis()))
}

fn handle(st: &mut State, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone(); // notification ⇒ không trả lời
    let res = match req["method"].as_str().unwrap_or("") {
        "initialize" => json!({"protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities":{"tools":{}}, "serverInfo":{"name":"quietclick","version":env!("CARGO_PKG_VERSION")}}),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let p = &req["params"];
            if p["name"] == "frame" {
                frame(p["arguments"]["app"].as_str().filter(|s| !s.is_empty()).unwrap_or(""))
                    .unwrap_or_else(|e| { native::stop(); json!({"content":[{"type":"text","text":e}],"isError":true}) })
            } else { match call(st, p["name"].as_str().unwrap_or(""), &p["arguments"]) {
                Ok(t) => json!({"content":[{"type":"text","text":t}]}),
                Err(e) => json!({"content":[{"type":"text","text":e}],"isError":true}),
            } }
        }
        m => return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":format!("unknown method: {m}")}})),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":res}))
}

fn main() {
    let mut st = State::new();
    let a: Vec<String> = std::env::args().skip(1).collect();
    // CLI để thử tay: quietclick observe "System Settings" [query] · quietclick act <app> '<steps json>' · quietclick shot <app>
    if let Some(cmd) = a.first() {
        let args = match cmd.as_str() {
            "observe" => json!({"app": a.get(1), "query": a.get(2)}),
            "act" => json!({"app": a.get(1), "steps": serde_json::from_str::<Value>(a.get(2).map(|s| s.as_str()).unwrap_or("[]")).unwrap_or(json!([]))}),
            _ => json!({"app": a.get(1)}),
        };
        match call(&mut st, cmd, &args) { Ok(s) => println!("{s}"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } }
        return;
    }
    let stdin = std::io::stdin(); let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() { continue }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle(&mut st, &req),
            Err(e) => Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}})),
        };
        if let Some(r) = resp { let _ = writeln!(out, "{r}"); let _ = out.flush(); }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn rpc(st: &mut State, v: Value) -> Value { handle(st, &v).unwrap() }
    #[test] fn mcp_co_ban() {
        let mut st = State::new();
        let r = rpc(&mut st, json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}));
        assert_eq!(r["result"]["serverInfo"]["name"], "quietclick");
        assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
        assert!(handle(&mut st, &json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let l = rpc(&mut st, json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
        let names: Vec<&str> = l["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["apps", "open", "observe", "act", "frame", "stop_frame", "shot"]);
        let e = rpc(&mut st, json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"act","arguments":{"app":"khong-co-app-nay","steps":[]}}}));
        assert_eq!(e["result"]["isError"], true);
        let e = rpc(&mut st, json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"observe","arguments":{}}}));
        assert_eq!(e["result"]["content"][0]["text"], "missing app");
        let e = rpc(&mut st, json!({"jsonrpc":"2.0","id":5,"method":"nope"}));
        assert_eq!(e["error"]["code"], -32601);
    }
    #[test] fn safe_controls() {
        let mut st = State::new();
        for op in ["hover","drag"] {
            assert!(step(&mut st, 0, &json!({"do":op})).unwrap_err().contains("global:true"));
        }
        let r = rpc(&mut st,json!({"id":1,"method":"tools/call","params":{"name":"frame","arguments":{}}}));
        assert_eq!(r["result"]["isError"],true);
        assert!(call(&mut st,"stop_frame",&json!({})).is_ok());
    }
    #[test] fn id_va_anh_chup() {
        assert_eq!(parse_id(&json!("e12")).unwrap(), 12);
        assert_eq!(parse_id(&json!(7)).unwrap(), 7);
        assert!(parse_id(&json!("ex")).is_err());
        let st = State::new();
        // Id khi chưa observe app đó ⇒ lỗi rõ ràng, không đoán.
        assert!(node(&st, 42, &json!("e1")).err().unwrap().contains("observe"));
    }
    #[test] fn ket_qua_ax() {
        assert!(ax_result("AXPress", 0).unwrap().is_ok());
        // Hết giờ chờ app ⇒ coi như có thể đã bấm, KHÔNG fallback click (tránh bấm 2 lần).
        assert!(ax_result("AXPress", ax::CANNOT_COMPLETE).unwrap().unwrap().contains("do not press again"));
        assert!(ax_result("AXPress", ax::ACTION_UNSUPPORTED).is_none());
        assert!(ax_result("AXPress", -25202).unwrap().is_err());
    }
    #[test] fn ten_app() {
        assert_eq!(bundle_name("/System/Applications/System Settings.app/Contents/MacOS/System Settings"), Some("System Settings"));
        assert_eq!(bundle_name("/Applications/Slack.app/Contents/Frameworks/Slack Helper.app/Contents/MacOS/Slack Helper"), None);
        assert_eq!(bundle_name("/usr/bin/python3"), None);
        assert!(is_chromium("Google Chrome") && is_chromium("Microsoft Edge Beta") && !is_chromium("Slack"));
    }
    #[test] fn ps_that() {
        // Chính tiến trình test phải nằm trong ps (kiểm parser trên dữ liệu thật).
        assert!(ps().iter().any(|(p, _)| *p == std::process::id() as i32));
        assert!(find_app(&std::process::id().to_string()).is_ok());
    }
}
