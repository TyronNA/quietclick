use crate::ax::Pt;
use crate::input::post;
use std::ffi::c_void;
type Event = *mut c_void;
extern "C" {
    fn CGEventCreate(src: *const c_void) -> Event;
    fn CGEventGetLocation(ev: Event) -> Pt;
    fn CFRelease(ev: *const c_void);
    fn CGEventCreateMouseEvent(src: *const c_void, kind: u32, p: Pt, button: u32) -> Event;
    fn CGEventSetIntegerValueField(ev: Event, field: u32, value: i64);
}
fn path(a: Pt, b: Pt) -> Vec<Pt> {
    let d = (b.x - a.x).hypot(b.y - a.y);
    if d < 0.5 {
        return vec![b];
    }
    let count = (d / 24.).ceil().clamp(6., 45.) as usize;
    (1..=count)
        .map(|i| {
            if i == count {
                return b;
            }
            let t = i as f64 / count as f64;
            let u = t * t * (3. - 2. * t);
            Pt {
                x: a.x + (b.x - a.x) * u,
                y: a.y + (b.y - a.y) * u,
            }
        })
        .collect()
}
fn event(kind: u32, p: Pt) -> Result<Event, String> {
    let e = unsafe { CGEventCreateMouseEvent(std::ptr::null(), kind, p, 0) };
    if e.is_null() {
        Err("could not create the mouse event".into())
    } else {
        Ok(e)
    }
}
pub fn glide(pid: i32, p: Pt) -> Result<(), String> {
    let a = unsafe {
        let ev = CGEventCreate(std::ptr::null());
        if ev.is_null() {
            return Err("could not read the cursor position".into());
        }
        let a = CGEventGetLocation(ev);
        CFRelease(ev);
        a
    };
    for q in path(a, p) {
        post(pid, true, event(5, q)?)
    }
    Ok(())
}
fn stroke(pid: i32, p: Pt, end: Pt, global: bool, count: i64, drag: bool) -> Result<(), String> {
    let up = event(2, end)?;
    let down = match event(1, p) {
        Ok(ev) => ev,
        Err(e) => {
            unsafe { CFRelease(up) };
            return Err(e);
        }
    };
    let result = (|| {
        unsafe {
            CGEventSetIntegerValueField(down, 1, count);
            CGEventSetIntegerValueField(up, 1, count)
        }
        post(pid, global, down);
        if drag {
            for q in path(p, end) {
                post(pid, global, event(6, q)?)
            }
        }
        Ok(())
    })();
    post(pid, global, up);
    result
}
pub fn click(pid: i32, p: Pt, global: bool, double: bool) -> Result<(), String> {
    if global {
        glide(pid, p)?
    }
    stroke(pid, p, p, global, 1, false)?;
    if double {
        stroke(pid, p, p, global, 2, false)?
    }
    Ok(())
}
pub fn drag(pid: i32, p: Pt, end: Pt) -> Result<(), String> {
    glide(pid, p)?;
    stroke(pid, p, end, true, 1, true)
}
#[test]
fn eased_path() {
    let a = Pt { x: -700., y: 20. };
    let b = Pt { x: 200., y: 20. };
    let v = path(a, b);
    assert_eq!(v.last(), Some(&b));
    assert!(v.windows(2).all(|w| w[0].x < w[1].x));
    assert!(v[0].x - a.x < v[18].x - v[17].x);
    assert_eq!(path(a, a), vec![a]);
}
