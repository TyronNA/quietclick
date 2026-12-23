//! Phím/chuột gửi thẳng vào một pid (CGEventPostToPid): không cướp con trỏ, không cần app ở trước mặt.
//! `global` = post vào HID như người thật — chỉ cho thứ bỏ qua event gửi theo pid (Dock, menu bar, vài app game).
use crate::ax::Pt;
use std::ffi::c_void;

type Ev = *mut c_void;
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(src: *const c_void, key: u16, down: bool) -> Ev;
    fn CGEventCreateScrollWheelEvent(src: *const c_void, units: u32, count: u32, w1: i32, ...) -> Ev;
    fn CGEventSetFlags(e: Ev, f: u64);
    fn CGEventSetLocation(e: Ev, p: Pt);
    fn CGEventKeyboardSetUnicodeString(e: Ev, len: usize, s: *const u16);
    fn CGEventPostToPid(pid: i32, e: Ev);
    fn CGEventPost(tap: u32, e: Ev);
    fn CGEventSourceSecondsSinceLastEventType(state: i32, t: u32) -> f64;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" { fn CFRelease(p: *const c_void); }

use std::sync::Mutex;
use std::time::Instant;
static LAST_GLOBAL: Mutex<Option<Instant>> = Mutex::new(None);

pub(crate) fn post(pid: i32, global: bool, e: Ev) {
    if e.is_null() { return }
    unsafe { if global { CGEventPost(0, e) } else { CGEventPostToPid(pid, e) }; CFRelease(e) }
    if global { *LAST_GLOBAL.lock().unwrap() = Some(Instant::now()) }
    std::thread::sleep(std::time::Duration::from_millis(8));
}

/// Giây kể từ lần cuối USER chạm phím/chuột. Event global của chính quietclick cũng đưa đồng hồ hệ thống về 0
/// ⇒ không có event nào mới hơn event của mình thì coi như user đang rảnh (nếu không, act sau tự chờ chính mình).
pub fn user_idle_secs() -> f64 {
    let sys = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
    own_adjusted(sys, LAST_GLOBAL.lock().unwrap().map(|t| t.elapsed().as_secs_f64()))
}

/// sys = giây từ event cuối của hệ thống; mine = giây từ event global cuối của quietclick.
pub fn own_adjusted(sys: f64, mine: Option<f64>) -> f64 {
    match mine { Some(m) if sys >= m - 0.05 => f64::MAX, _ => sys }
}

const CMD: u64 = 0x100000; pub const SHIFT: u64 = 0x20000; const ALT: u64 = 0x80000; const CTRL: u64 = 0x40000; const FN: u64 = 0x800000;

// Mã phím ANSI (Carbon kVK_*).
fn keycode(k: &str) -> Option<u16> {
    let t: &[(&str, u16)] = &[
        ("a",0),("s",1),("d",2),("f",3),("h",4),("g",5),("z",6),("x",7),("c",8),("v",9),("b",11),("q",12),("w",13),("e",14),("r",15),
        ("y",16),("t",17),("1",18),("2",19),("3",20),("4",21),("6",22),("5",23),("=",24),("9",25),("7",26),("-",27),("8",28),("0",29),
        ("]",30),("o",31),("u",32),("[",33),("i",34),("p",35),("l",37),("j",38),("'",39),("k",40),(";",41),("\\",42),(",",43),("/",44),
        ("n",45),("m",46),(".",47),("`",50),("return",36),("enter",36),("tab",48),("space",49),("delete",51),("backspace",51),("escape",53),("esc",53),
        ("forwarddelete",117),("home",115),("end",119),("pageup",116),("pagedown",121),("left",123),("right",124),("down",125),("up",126),
        ("f1",122),("f2",120),("f3",99),("f4",118),("f5",96),("f6",97),("f7",98),("f8",100),("f9",101),("f10",109),("f11",103),("f12",111),
    ];
    t.iter().find(|(n, _)| *n == k).map(|(_, c)| *c)
}

/// "cmd+shift+g", "return", "ctrl+a" → (flags, keycode)
pub fn parse_combo(s: &str) -> Result<(u64, u16), String> {
    let mut f = 0; let mut key = None;
    for p in s.to_lowercase().split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match p {
            "cmd" | "command" | "super" => f |= CMD, "shift" => f |= SHIFT, "alt" | "opt" | "option" => f |= ALT,
            "ctrl" | "control" => f |= CTRL, "fn" => f |= FN,
            k => key = Some(keycode(k).ok_or(format!("unknown key: {k}"))?),
        }
    }
    // Phím mũi tên/F cần cờ fn+numpad, thiếu thì vài app (Finder) lờ đi.
    let k = key.ok_or("missing main key")?;
    if (115..=126).contains(&k) || matches!(k, 96..=111 | 117 | 118 | 120 | 122) { f |= FN }
    Ok((f, k))
}

pub fn key(pid: i32, combo: &str, global: bool) -> Result<(), String> {
    let (f, k) = parse_combo(combo)?;
    for down in [true, false] {
        let e = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), k, down) };
        unsafe { CGEventSetFlags(e, f) };
        post(pid, global, e);
    }
    Ok(())
}

/// Gõ chuỗi bất kỳ (kể cả tiếng Việt có dấu) bằng unicode event — không phụ thuộc bộ gõ/bàn phím đang bật.
pub fn type_text(pid: i32, s: &str, global: bool) {
    for chunk in utf16_chunks(s, 16) {
        for down in [true, false] {
            let e = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), 0, down) };
            unsafe { CGEventKeyboardSetUnicodeString(e, chunk.len(), chunk.as_ptr()) };
            post(pid, global, e);
        }
    }
}

/// Cắt theo ranh giới ký tự (≤ max đơn vị UTF-16/khúc, giới hạn của CGEventKeyboardSetUnicodeString)
/// — cắt giữa cặp surrogate là emoji ra rác.
pub fn utf16_chunks(s: &str, max: usize) -> Vec<Vec<u16>> {
    let mut out: Vec<Vec<u16>> = vec![]; let mut cur = vec![]; let mut buf = [0u16; 2];
    for c in s.chars() {
        let u = c.encode_utf16(&mut buf);
        if cur.len() + u.len() > max { out.push(std::mem::take(&mut cur)) }
        cur.extend_from_slice(u);
    }
    if !cur.is_empty() { out.push(cur) }
    out
}

/// dy = số dòng; dy > 0 = cuộn xuống (nội dung đi lên). Delta bánh xe CG dương là cuộn lên ⇒ đảo dấu.
pub fn wheel_delta(dy: i32) -> i32 { -dy.clamp(-50, 50) }

pub fn scroll(pid: i32, p: Pt, dy: i32, global: bool) {
    // Đơn vị dòng (kCGScrollEventUnitLine = 1); pixel (0) thì 1 nấc chỉ vài px, gần như không nhúc nhích.
    let e = unsafe { CGEventCreateScrollWheelEvent(std::ptr::null(), 1, 1, wheel_delta(dy)) };
    unsafe { CGEventSetLocation(e, p) };
    post(pid, global, e);
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn to_hop_phim() {
        assert_eq!(parse_combo("cmd+shift+g").unwrap(), (CMD | SHIFT, 5));
        assert_eq!(parse_combo("Return").unwrap(), (0, 36));
        assert_eq!(parse_combo("down").unwrap(), (FN, 125));
        assert!(parse_combo("cmd+").is_err());
        assert!(parse_combo("hyper+x").is_err());
    }
    #[test] fn cat_utf16() {
        let c = utf16_chunks("ab😀cd", 3);
        assert_eq!(c.iter().map(|x| x.len()).collect::<Vec<_>>(), vec![2, 3, 1]); // 😀 = 2 đơn vị, không bị chặt
        assert_eq!(String::from_utf16(&c.concat()).unwrap(), "ab😀cd");
        assert_eq!(utf16_chunks("Tiếng Việt có dấu", 16).concat().len(), "Tiếng Việt có dấu".encode_utf16().count());
        assert!(utf16_chunks("", 16).is_empty());
    }
    #[test] fn khong_nham_minh_la_user() {
        assert_eq!(own_adjusted(0.3, Some(0.3)), f64::MAX);   // event cuối là của mình
        assert_eq!(own_adjusted(0.1, Some(0.8)), 0.1);        // user gõ sau mình
        assert_eq!(own_adjusted(4.0, None), 4.0);
    }
    #[test] fn chieu_cuon() { assert_eq!(wheel_delta(3), -3); assert_eq!(wheel_delta(-2), 2); assert_eq!(wheel_delta(999), -50); }
}
