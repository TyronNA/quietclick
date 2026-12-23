//! Accessibility (AX) — đọc cây UI và bấm/điền theo phần tử, không đụng chuột thật.
use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType, CFTypeRef};
use core_foundation::boolean::CFBoolean;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::url::CFURL;
use core_foundation_sys::array::{CFArrayGetCount, CFArrayGetTypeID, CFArrayGetValueAtIndex, CFArrayRef};
use core_foundation_sys::base::{CFGetTypeID, CFRelease, CFRetain};
use std::ffi::c_void;

pub type El = *const c_void;

#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Pt { pub x: f64, pub y: f64 }
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Sz { pub w: f64, pub h: f64 }

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> El;
    fn AXUIElementCreateSystemWide() -> El;
    fn AXUIElementCopyAttributeValue(e: El, a: CFStringRef, v: *mut CFTypeRef) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(e: El, attrs: CFArrayRef, opts: u32, v: *mut CFArrayRef) -> i32;
    fn AXUIElementSetAttributeValue(e: El, a: CFStringRef, v: CFTypeRef) -> i32;
    fn AXUIElementPerformAction(e: El, a: CFStringRef) -> i32;
    fn AXUIElementCopyActionNames(e: El, names: *mut CFArrayRef) -> i32;
    fn AXUIElementGetPid(e: El, pid: *mut i32) -> i32;
    fn AXUIElementSetMessagingTimeout(e: El, t: f32) -> i32;
    fn AXUIElementGetTypeID() -> usize;
    fn AXValueGetValue(v: CFTypeRef, t: u32, out: *mut c_void) -> bool;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetType(v: CFTypeRef) -> u32;
    pub fn AXIsProcessTrusted() -> bool;
}

// AXError.h
pub const CANNOT_COMPLETE: i32 = -25204;
pub const ACTION_UNSUPPORTED: i32 = -25206;
pub fn err_name(r: i32) -> &'static str {
    match r {
        0 => "ok", -25200 => "Failure", -25201 => "IllegalArgument", -25202 => "InvalidUIElement (the element is gone — observe again)",
        -25204 => "CannotComplete (the app did not answer in time)", -25205 => "AttributeUnsupported", -25206 => "ActionUnsupported",
        -25208 => "NotImplemented", -25211 => "APIDisabled (no Accessibility permission)", -25212 => "NoValue", _ => "other AX error",
    }
}

/// Giữ 1 tham chiếu AX (đã retain); drop thì release.
pub struct Ref(pub El);
impl Drop for Ref { fn drop(&mut self) { if !self.0.is_null() { unsafe { CFRelease(self.0) } } } }

pub fn app(pid: i32) -> Ref {
    let e = unsafe { AXUIElementCreateApplication(pid) };
    // App treo (đang build, beachball) làm mọi lệnh AX chờ 6 s mặc định ⇒ cắt còn 1.5 s.
    unsafe { AXUIElementSetMessagingTimeout(e, 1.5) };
    Ref(e)
}

/// Electron chỉ dựng cây AX phần web khi có trợ năng ⇒ bật cờ dành cho tool bên thứ ba (AXManualAccessibility).
/// Chromium (Chrome/Edge/Brave/Arc) nghe cờ của screen reader (AXEnhancedUserInterface); cờ này làm vài app
/// khác đổi cách animate/đặt cửa sổ ⇒ chỉ bật cho trình duyệt họ Chromium. Trả true nếu vừa bật lần đầu.
pub fn enable_web_tree(pid: i32, a: El, chromium: bool) -> bool {
    // Nhớ theo pid thay vì đọc cờ ngược lại: Slack trả AXManualAccessibility = số 0 kể cả SAU khi đã bật
    // ⇒ đọc lại thì lần observe nào cũng tưởng "vừa bật" và ngủ 500 ms (đo: 104 → 611 ms/lần).
    static DONE: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());
    let mut done = DONE.lock().unwrap();
    if done.contains(&pid) { return false }
    done.push(pid);
    let mut newly = false;
    for (k, on) in [("AXManualAccessibility", true), ("AXEnhancedUserInterface", chromium)] {
        if on && flag(a, k) != Some(true) && set_flag(a, k, true) == 0 { newly = true }
    }
    newly
}

fn get(e: El, name: &str) -> Option<CFType> {
    let mut v: CFTypeRef = std::ptr::null();
    let k = CFString::new(name);
    let r = unsafe { AXUIElementCopyAttributeValue(e, k.as_concrete_TypeRef(), &mut v) };
    (r == 0 && !v.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(v) })
}

fn as_text(v: &CFType) -> Option<String> {
    if let Some(s) = v.downcast::<CFString>() { let s = s.to_string(); return (!s.is_empty()).then_some(s) }
    if let Some(n) = v.downcast::<CFNumber>() { return n.to_f64().map(|f| if f.fract() == 0.0 { format!("{}", f as i64) } else { format!("{f:.2}") }) }
    if let Some(b) = v.downcast::<CFBoolean>() { return Some(bool::from(b).to_string()) }
    None
}

pub fn text(e: El, name: &str) -> Option<String> { as_text(&get(e, name)?) }
pub fn flag(e: El, name: &str) -> Option<bool> { get(e, name)?.downcast::<CFBoolean>().map(bool::from) }

fn is_elem(r: CFTypeRef) -> bool { !r.is_null() && unsafe { CFGetTypeID(r) } == unsafe { AXUIElementGetTypeID() } }

fn as_elem(v: &CFType) -> Option<Ref> {
    let r = v.as_CFTypeRef();
    is_elem(r).then(|| { unsafe { CFRetain(r) }; Ref(r) })
}

fn as_list(v: &CFType) -> Vec<Ref> {
    let a = v.as_CFTypeRef();
    if unsafe { CFGetTypeID(a) } != unsafe { CFArrayGetTypeID() } { return vec![] }
    let n = unsafe { CFArrayGetCount(a as CFArrayRef) };
    (0..n).filter_map(|i| {
        let c = unsafe { CFArrayGetValueAtIndex(a as CFArrayRef, i) };
        is_elem(c).then(|| { unsafe { CFRetain(c) }; Ref(c) })
    }).collect()
}

fn as_axvalue<T: Default>(v: &CFType, ty: u32) -> Option<T> {
    let r = v.as_CFTypeRef();
    if unsafe { CFGetTypeID(r) } != unsafe { AXValueGetTypeID() } || unsafe { AXValueGetType(r) } != ty { return None }
    let mut out = T::default();
    unsafe { AXValueGetValue(r, ty, &mut out as *mut T as *mut c_void) }.then_some(out)
}

pub fn same(a: El, b: El) -> bool { unsafe { core_foundation_sys::base::CFEqual(a, b) != 0 } }
pub fn elem(e: El, name: &str) -> Option<Ref> { as_elem(&get(e, name)?) }
pub fn list(e: El, name: &str) -> Vec<Ref> { get(e, name).map(|v| as_list(&v)).unwrap_or_default() }

pub fn frame(e: El) -> Option<(Pt, Sz)> {
    Some((as_axvalue(&get(e, "AXPosition")?, 1)?, as_axvalue(&get(e, "AXSize")?, 2)?))
}

pub fn actions(e: El) -> Vec<String> {
    let mut a: CFArrayRef = std::ptr::null();
    if unsafe { AXUIElementCopyActionNames(e, &mut a) } != 0 || a.is_null() { return vec![] }
    let arr = unsafe { CFType::wrap_under_create_rule(a as CFTypeRef) };
    let n = unsafe { CFArrayGetCount(a) };
    let out = (0..n).filter_map(|i| {
        let s = unsafe { CFArrayGetValueAtIndex(a, i) };
        (!s.is_null() && unsafe { CFGetTypeID(s) } == CFString::type_id()).then(|| unsafe { CFString::wrap_under_get_rule(s as CFStringRef) }.to_string())
    }).collect();
    drop(arr); out
}

pub fn perform(e: El, action: &str) -> i32 { let k = CFString::new(action); unsafe { AXUIElementPerformAction(e, k.as_concrete_TypeRef()) } }

pub fn set_text(e: El, name: &str, v: &str) -> i32 {
    let (k, s) = (CFString::new(name), CFString::new(v));
    unsafe { AXUIElementSetAttributeValue(e, k.as_concrete_TypeRef(), s.as_CFTypeRef()) }
}

pub fn set_flag(e: El, name: &str, v: bool) -> i32 {
    let (k, b) = (CFString::new(name), if v { CFBoolean::true_value() } else { CFBoolean::false_value() });
    unsafe { AXUIElementSetAttributeValue(e, k.as_concrete_TypeRef(), b.as_CFTypeRef()) }
}

/// pid của app đang ở trước mặt user (để biết có đang giành app với user không).
pub fn frontmost_pid() -> Option<i32> {
    let sw = Ref(unsafe { AXUIElementCreateSystemWide() });
    let a = elem(sw.0, "AXFocusedApplication")?;
    let mut pid = 0;
    (unsafe { AXUIElementGetPid(a.0, &mut pid) } == 0).then_some(pid)
}

pub struct Node { pub el: Ref, pub depth: usize, pub role: String, pub sub: String, pub label: String, pub value: String, pub frame: Option<(Pt, Sz)>, pub enabled: bool, pub secure: bool }

// Vỏ bố cục: không có chữ thì không in, chỉ đi xuống con — cây SwiftUI lồng group rất sâu.
// AXRow KHÔNG nằm đây: dòng sidebar/bảng thường không có nhãn riêng nhưng là thứ phải chọn (select).
const SHELL: &[&str] = &["AXGroup", "AXScrollArea", "AXSplitGroup", "AXLayoutArea", "AXLayoutItem", "AXUnknown", "AXList", "AXOutline", "AXTable", "AXCell", "AXColumn"];

// Thứ tự cố định — `read` lấy theo chỉ số.
const ATTRS: &[&str] = &["AXRole", "AXSubrole", "AXTitle", "AXDescription", "AXHelp", "AXPlaceholderValue", "AXIdentifier", "AXValue", "AXPosition", "AXSize", "AXEnabled", "AXChildren"];

struct Raw { role: String, sub: String, label: String, value: String, frame: Option<(Pt, Sz)>, enabled: bool, kids: Vec<Ref> }

// Một lần IPC cho cả 12 thuộc tính thay vì 12 lần. App không hỗ trợ ⇒ hỏi từng cái.
fn read(e: El) -> Raw {
    let keys: Vec<CFString> = ATTRS.iter().map(|s| CFString::new(s)).collect();
    let arr = CFArray::from_CFTypes(&keys);
    let mut out: CFArrayRef = std::ptr::null();
    let r = unsafe { AXUIElementCopyMultipleAttributeValues(e, arr.as_concrete_TypeRef(), 0, &mut out) };
    let vals: Vec<Option<CFType>> = if r == 0 && !out.is_null() {
        let owned = unsafe { CFType::wrap_under_create_rule(out as CFTypeRef) };
        let n = unsafe { CFArrayGetCount(out) } as usize;
        // Thuộc tính không có ⇒ CFNull hoặc AXValue kiểu lỗi; các as_* đều trả None với 2 loại đó.
        let v = (0..ATTRS.len()).map(|i| {
            if i >= n { return None }
            let p = unsafe { CFArrayGetValueAtIndex(out, i as isize) };
            (!p.is_null()).then(|| unsafe { CFType::wrap_under_get_rule(p) })
        }).collect();
        drop(owned); v
    } else { ATTRS.iter().map(|k| get(e, k)).collect() };
    let at = |i: usize| vals.get(i).and_then(|v| v.as_ref());
    let t = |i: usize| at(i).and_then(as_text).unwrap_or_default();
    let sub = t(1);
    let frame = match (at(8), at(9)) { (Some(p), Some(s)) => as_axvalue::<Pt>(p, 1).zip(as_axvalue::<Sz>(s, 2)), _ => None };
    Raw {
        role: t(0),
        label: (2..=6).map(t).find(|s| !s.is_empty()).unwrap_or_default(),
        // Ô mật khẩu: không bao giờ đọc giá trị.
        value: if sub == "AXSecureTextField" { String::new() } else { t(7) },
        sub, frame,
        enabled: at(10).and_then(|v| v.downcast::<CFBoolean>()).map(bool::from).unwrap_or(true),
        kids: at(11).map(as_list).unwrap_or_default(),
    }
}

pub fn walk(root: El, max_visit: usize) -> Vec<Node> {
    fn rec(e: El, d: usize, out: &mut Vec<Node>, visited: &mut usize, max: usize) {
        if *visited >= max || d > 40 { return }
        *visited += 1;
        let r = read(e);
        let keep = !(SHELL.contains(&r.role.as_str()) && r.label.is_empty() && r.value.is_empty());
        if keep {
            unsafe { CFRetain(e) };
            let secure = r.sub == "AXSecureTextField";
            out.push(Node { el: Ref(e), depth: d, role: r.role, sub: r.sub, label: r.label, value: r.value, frame: r.frame, enabled: r.enabled, secure });
        }
        for k in &r.kids { rec(k.0, if keep { d + 1 } else { d }, out, visited, max) }
    }
    let mut out = vec![]; let mut visited = 0;
    rec(root, 0, &mut out, &mut visited, max_visit);
    out
}

/// URL các trang web đang hiện (vùng web ngoài cùng; bỏ iframe quảng cáo/nhúng bên trong).
pub fn page_urls(nodes: &[Node]) -> Vec<String> {
    let mut out = vec![]; let mut inside: Option<usize> = None;
    for n in nodes {
        if inside.is_some_and(|d| n.depth <= d) { inside = None }
        if inside.is_none() && n.role == "AXWebArea" {
            inside = Some(n.depth);
            // Không đọc được ⇒ chuỗi rỗng, để bên gọi coi là trang chưa rõ.
            out.push(get(n.el.0, "AXURL").and_then(|v| v.downcast::<CFURL>()).map(|u| u.get_string().to_string()).unwrap_or_default());
        }
    }
    out
}

pub fn cut(s: &str, n: usize) -> String {
    let s = s.replace('\n', " ");
    if s.chars().count() <= n { s } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

pub fn line(id: usize, n: &Node) -> String {
    let mut s = format!("{}e{} {}", "  ".repeat(n.depth.min(12)), id, n.role.trim_start_matches("AX"));
    if !n.sub.is_empty() && n.sub != "AXUnknown" { s += &format!("/{}", n.sub.trim_start_matches("AX")) }
    if !n.label.is_empty() { s += &format!(" \"{}\"", cut(&n.label, 80)) }
    if n.secure { s += " [••••]" } else if !n.value.is_empty() { s += &format!(" [{}]", cut(&n.value, 80)) }
    // Menu đóng có frame 0x0 — in ra chỉ thêm nhiễu.
    if let Some((p, z)) = n.frame { if z.w > 0.0 && z.h > 0.0 { s += &format!(" @{},{} {}x{}", p.x as i64, p.y as i64, z.w as i64, z.h as i64) } }
    if !n.enabled { s += " (off)" }
    s
}

#[cfg(test)]
mod t {
    use super::*;
    fn n(role: &str, label: &str, value: &str, w: f64, secure: bool) -> Node {
        Node { el: Ref(std::ptr::null()), depth: 1, role: role.into(), sub: if secure { "AXSecureTextField".into() } else { String::new() }, label: label.into(), value: value.into(), frame: Some((Pt { x: 10.0, y: 20.0 }, Sz { w, h: 5.0 })), enabled: true, secure }
    }
    #[test] fn dong_hien_thi() {
        assert_eq!(line(3, &n("AXButton", "Done", "", 30.0, false)), "  e3 Button \"Done\" @10,20 30x5");
        assert_eq!(line(4, &n("AXMenuItem", "New", "", 0.0, false)), "  e4 MenuItem \"New\"");
        // Ô mật khẩu không bao giờ lộ giá trị, kể cả khi Node lỡ giữ.
        let l = line(5, &n("AXTextField", "Pass", "hunter2", 30.0, true));
        assert!(l.contains("[••••]") && !l.contains("hunter2"));
    }
    #[test] fn ten_loi() { assert!(err_name(CANNOT_COMPLETE).starts_with("CannotComplete")); assert_eq!(err_name(1), "other AX error"); }
    #[test] fn cat_chuoi() { assert_eq!(cut("ab\ncd", 10), "ab cd"); assert_eq!(cut("Tiếng Việt", 5), "Tiếng…"); }
}

/// Vùng cuộn gần nhất chứa `e` mà có thanh cuộn dọc: (vùng, thanh).
fn scroller(e: El) -> Option<(Ref, Ref)> {
    unsafe { CFRetain(e) }; let mut cur = Ref(e);
    for _ in 0..20 {
        if text(cur.0, "AXRole").as_deref() == Some("AXScrollArea") { if let Some(b) = elem(cur.0, "AXVerticalScrollBar") { return Some((cur, b)) } }
        cur = elem(cur.0, "AXParent")?;
    }
    None
}

/// Cuộn `px` điểm (>0 xuống) bằng cách đặt giá trị thanh cuộn: chạy ở nền, không cần sự kiện chuột.
/// None = không có thanh cuộn; Some(false) = đã ở cuối/đầu.
pub fn scroll_bar(e: El, px: f64) -> Option<bool> {
    let (area, bar) = scroller(e)?;
    let num = |v: CFType| v.downcast::<CFNumber>().and_then(|n| n.to_f64());
    let v = num(get(bar.0, "AXValue")?)?;
    let view = frame(area.0)?.1.h;
    let content = list(area.0, "AXChildren").iter().filter(|c| text(c.0, "AXRole").as_deref() != Some("AXScrollBar")).filter_map(|c| frame(c.0)).map(|f| f.1.h).fold(0.0, f64::max);
    if content <= view + 1.0 { return None }
    let next = (v + px / (content - view)).clamp(0.0, 1.0);
    if (next - v).abs() < 1e-6 { return Some(false) }
    let (k, n) = (CFString::new("AXValue"), CFNumber::from(next));
    (unsafe { AXUIElementSetAttributeValue(bar.0, k.as_concrete_TypeRef(), n.as_CFTypeRef()) } == 0).then_some(true)
}

/// Chữ đầu tiên trong một dòng danh sách (tên file, tên người): thứ nhận ra dòng đó là dòng nào.
pub fn row_text<'a>(nodes: impl IntoIterator<Item = &'a Node>) -> Option<String> {
    nodes.into_iter().filter(|n| matches!(n.role.as_str(), "AXStaticText" | "AXTextField" | "AXTextArea"))
        .find_map(|n| [&n.value, &n.label].into_iter().find(|s| !s.is_empty()).cloned())
}

pub fn in_row(e: El) -> bool {
    let mut cur = elem(e, "AXParent");
    for _ in 0..4 { match cur { Some(p) if text(p.0, "AXRole").as_deref() == Some("AXRow") => return true, Some(p) => cur = elem(p.0, "AXParent"), None => return false } }
    false
}

pub fn validate(n: &Node) -> Result<(), String> {
    let now = read(n.el.0);
    if now.role.is_empty() || now.role != n.role || now.sub != n.sub || now.label != n.label {
        return Err("the element changed or is gone, observe again".into())
    }
    // Danh sách sắp xếp lại thì phần tử giữ nguyên, chỉ chữ đổi ⇒ id cũ trỏ sang file/người khác.
    if matches!(n.role.as_str(), "AXStaticText" | "AXTextField") && !n.secure && now.value != n.value && in_row(n.el.0) {
        return Err(format!("this row was \"{}\" when observed and is now \"{}\" (the list changed) — nothing done, observe again", cut(&n.value, 60), cut(&now.value, 60)))
    }
    if !now.enabled { return Err("the element is disabled".into()) }
    Ok(())
}

/// Mục menu có phím tắt ⌘<ch> (chỉ Command, không kèm phím khác) trong menu bar của app.
/// Bấm mục menu qua AX chạy cả khi app ở dưới nền — phím tắt gửi theo pid thì app lờ đi khi không active.
pub fn menu_item_by_cmd(app: El, ch: &str) -> Option<Ref> {
    fn rec(e: El, ch: &str, d: usize) -> Option<Ref> {
        if d > 4 { return None }
        for k in list(e, "AXChildren") {
            let is_item = text(k.0, "AXRole").as_deref() == Some("AXMenuItem");
            // AXMenuItemCmdModifiers = 0 nghĩa là chỉ ⌘ (bit 3 = "không có ⌘", các bit khác = ⇧⌥⌃).
            if is_item && text(k.0, "AXMenuItemCmdChar").is_some_and(|c| c.eq_ignore_ascii_case(ch)) && text(k.0, "AXMenuItemCmdModifiers").as_deref() == Some("0") {
                return Some(k);
            }
            if let Some(r) = rec(k.0, ch, d + 1) { return Some(r) }
        }
        None
    }
    let bar = elem(app, "AXMenuBar")?;
    rec(bar.0, ch, 0)
}
