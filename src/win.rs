//! Tìm CGWindowID của cửa sổ AX để `screencapture -l` chụp đúng cửa sổ đó, kể cả khi bị cửa sổ khác che.
use crate::ax::{Pt, Sz};
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation_sys::array::{CFArrayGetCount, CFArrayGetValueAtIndex, CFArrayRef};

#[repr(C)] #[derive(Default)] struct Rect { o: Pt, s: Sz }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> CFArrayRef;
    fn CGRectMakeWithDictionaryRepresentation(d: CFDictionaryRef, r: *mut Rect) -> bool;
    static kCGWindowOwnerPID: CFStringRef;
    static kCGWindowNumber: CFStringRef;
    static kCGWindowLayer: CFStringRef;
    static kCGWindowBounds: CFStringRef;
}

pub struct Win { pub pid: i32, pub id: u32, pub layer: i32, pub frame: (Pt, Sz) }

pub fn all() -> Vec<Win> {
    // kCGWindowListOptionAll (0): gồm cả cửa sổ bị che / ở Space khác — đúng thứ cần cho chụp riêng.
    let a = unsafe { CGWindowListCopyWindowInfo(0, 0) };
    if a.is_null() { return vec![] }
    let owned = unsafe { CFType::wrap_under_create_rule(a as *const _) };
    let n = unsafe { CFArrayGetCount(a) };
    let key = |k: CFStringRef| unsafe { CFString::wrap_under_get_rule(k) };
    let (kp, kn, kl, kb) = unsafe { (key(kCGWindowOwnerPID), key(kCGWindowNumber), key(kCGWindowLayer), key(kCGWindowBounds)) };
    let out = (0..n).filter_map(|i| {
        let d: CFDictionary<CFString, CFType> = unsafe { CFDictionary::wrap_under_get_rule(CFArrayGetValueAtIndex(a, i) as CFDictionaryRef) };
        let num = |k: &CFString| d.find(k).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64());
        let b = d.find(&kb)?;
        let mut r = Rect::default();
        unsafe { CGRectMakeWithDictionaryRepresentation(b.as_CFTypeRef() as CFDictionaryRef, &mut r) }.then_some(())?;
        Some(Win { pid: num(&kp)? as i32, id: num(&kn)? as u32, layer: num(&kl).unwrap_or(0) as i32, frame: (r.o, r.s) })
    }).collect();
    drop(owned); out
}

/// Cửa sổ thường (layer 0) của pid có khung gần khung AX nhất. Sai lệch > 8 pt ⇒ không phải nó.
pub fn pick(wins: &[Win], pid: i32, f: (Pt, Sz)) -> Option<u32> {
    let dist = |w: &Win| (w.frame.0.x - f.0.x).abs() + (w.frame.0.y - f.0.y).abs() + (w.frame.1.w - f.1.w).abs() + (w.frame.1.h - f.1.h).abs();
    wins.iter().filter(|w| w.pid == pid && w.layer == 0).map(|w| (dist(w), w.id)).filter(|(d, _)| *d <= 8.0)
        .min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

#[cfg(test)]
mod t {
    use super::*;
    fn w(pid: i32, id: u32, layer: i32, x: f64) -> Win { Win { pid, id, layer, frame: (Pt { x, y: 100.0 }, Sz { w: 740.0, h: 625.0 }) } }
    #[test] fn chon_cua_so() {
        let f = (Pt { x: 306.0, y: 100.0 }, Sz { w: 740.0, h: 625.0 });
        let ws = [w(9, 1, 0, 0.0), w(7, 2, 0, 306.0), w(9, 3, 25, 306.0), w(9, 4, 0, 307.0), w(9, 5, 0, 306.0)];
        assert_eq!(pick(&ws, 9, f), Some(5));      // khớp tuyệt đối thắng khớp lệch 1 pt; bỏ pid khác, layer khác
        assert_eq!(pick(&ws[..1], 9, f), None);    // lệch quá xa ⇒ không đoán bừa
    }
}
