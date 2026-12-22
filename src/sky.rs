//! Gõ/bấm nền cho app Chromium/Electron (sky.m): event thường gửi theo pid bị trang web lờ đi khi app không active.
use crate::ax::{self, El, Pt};
use crate::{input, win};

extern "C" {
    fn skyReady() -> bool;
    fn skyBegin(wid: u32) -> bool;
    fn skyEnd(wid: u32);
    fn skyKey(pid: i32, wid: u32, code: u16, flags: u64, chars: *const u16, len: usize);
    fn skyClick(pid: i32, wid: u32, x: f64, y: f64, lx: f64, ly: f64, count: i32) -> bool;
    fn skyScroll(pid: i32, wid: u32, x: f64, y: f64, lx: f64, ly: f64, px: i32);
    fn winClick(pid: i32, wid: u32, lx: f64, ly: f64, count: i32) -> bool;
    fn axWindowID(win: El) -> u32;
    fn proc_pidpath(pid: i32, buf: *mut u8, len: u32) -> i32;
}

fn exe(pid: i32) -> String {
    let mut b = [0u8; 4096];
    let n = unsafe { proc_pidpath(pid, b.as_mut_ptr(), b.len() as u32) };
    String::from_utf8_lossy(&b[..n.max(0) as usize]).into_owned()
}

/// App vẽ giao diện bằng Chromium (trình duyệt, Electron, CEF)?
pub fn is_web_app(pid: i32) -> bool {
    let p = exe(pid);
    let Some(i) = p.find(".app/Contents/MacOS/") else { return false };
    let f = format!("{}.app/Contents/Frameworks", &p[..i]);
    crate::is_chromium(p[..i].rsplit('/').next().unwrap_or(""))
        || ["Electron Framework.framework", "Chromium Embedded Framework.framework"].iter().any(|n| std::path::Path::new(&f).join(n).exists())
}

/// Cửa sổ chứa `el`, không có thì cửa sổ đang focus của app.
fn window_id(pid: i32, el: Option<El>) -> Option<u32> {
    let a = ax::app(pid);
    let w = el.and_then(|e| ax::elem(e, "AXWindow")).or_else(|| ax::elem(a.0, "AXFocusedWindow")).or_else(|| ax::elem(a.0, "AXMainWindow"))
        .or_else(|| ax::list(a.0, "AXWindows").into_iter().next())?;
    Some(unsafe { axWindowID(w.0) }).filter(|w| *w != 0)
}

/// Toạ độ màn hình ⇒ toạ độ trong cửa sổ; None = ngoài cửa sổ.
fn local(wid: u32, p: Pt) -> Option<Pt> {
    let (o, z) = win::all().into_iter().find(|w| w.id == wid)?.frame;
    let q = Pt { x: p.x - o.x, y: p.y - o.y };
    (q.x >= 0.0 && q.y >= 0.0 && q.x <= z.w && q.y <= z.h).then_some(q)
}

/// Bấm vào app không phải web mà không di chuột, không đưa app lên trước. false = chưa bấm gì.
pub fn click_window(pid: i32, el: Option<El>, p: Pt, double: bool) -> bool {
    if is_web_app(pid) { return false }
    let Some((wid, q)) = window_id(pid, el).and_then(|w| Some((w, local(w, p)?))) else { return false };
    unsafe { winClick(pid, wid, q.x, q.y, if double { 2 } else { 1 }) }
}

/// Phiên "tưởng là active" của một cửa sổ. None = không cần (app đang ở trước) hoặc không dùng được ⇒ đi đường cũ.
pub struct Sky { pid: i32, wid: u32 }
impl Sky {
    pub fn begin(pid: i32, el: Option<El>) -> Option<Sky> {
        if ax::frontmost_pid() == Some(pid) || !is_web_app(pid) || !unsafe { skyReady() } { return None }
        let wid = window_id(pid, el)?;
        unsafe { skyBegin(wid) }.then_some(Sky { pid, wid })
    }
    pub fn key(&self, flags: u64, code: u16) { unsafe { skyKey(self.pid, self.wid, code, flags, std::ptr::null(), 0) } }
    pub fn text(&self, s: &str) {
        for c in s.chars() {
            match c {
                // Shift+Return: xuống dòng mà không gửi tin trong khung chat.
                '\n' => self.key(input::SHIFT, 36),
                '\r' => {}
                _ => { let mut b = [0u16; 2]; let u = c.encode_utf16(&mut b); unsafe { skyKey(self.pid, self.wid, 0, 0, u.as_ptr(), u.len()) } }
            }
        }
    }
    /// false = điểm nằm ngoài cửa sổ này, chưa bấm gì.
    pub fn click(&self, p: Pt, double: bool) -> bool {
        let Some(q) = local(self.wid, p) else { return false };
        unsafe { skyClick(self.pid, self.wid, p.x, p.y, q.x, q.y, if double { 2 } else { 1 }) }
    }
    pub fn scroll(&self, p: Pt, px: i32) -> bool {
        let Some(q) = local(self.wid, p) else { return false };
        unsafe { skyScroll(self.pid, self.wid, p.x, p.y, q.x, q.y, px) }; true
    }
}
impl Drop for Sky {
    fn drop(&mut self) {
        std::thread::sleep(std::time::Duration::from_millis(60)); // phím cuối còn trong hàng đợi của app
        // User vừa tự đưa app lên trước thì nó active thật — đừng báo ngược lại.
        if ax::frontmost_pid() != Some(self.pid) { unsafe { skyEnd(self.wid) } }
    }
}

#[derive(Debug, PartialEq)] pub enum Landed { Yes, Changed, No }
/// So giá trị ô trước/sau khi gõ. Bỏ khoảng trắng: ô web đổi dấu cách thành nbsp, xuống dòng thành thẻ.
pub fn landed(before: &str, after: &str, text: &str) -> Landed {
    let q = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '\u{200b}' && *c != '\u{feff}').collect::<String>();
    if before == after { Landed::No } else if q(after).contains(&q(text)) { Landed::Yes } else { Landed::Changed }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn doc_lai_o() {
        assert_eq!(landed("", "", "xin chào"), Landed::No);
        assert_eq!(landed("a", "a xin\u{a0}chào", " xin chào"), Landed::Yes);
        assert_eq!(landed("", "dòng 1\n\ndòng 2", "dòng 1\ndòng 2"), Landed::Yes);
        assert_eq!(landed("", "xin ch", "xin chào"), Landed::Changed);
    }
    #[test] fn app_khong_phai_web() { assert!(!is_web_app(std::process::id() as i32) && !is_web_app(0)); }
}
