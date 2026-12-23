use std::cell::UnsafeCell;
use std::ffi::{c_char, c_void, CStr};

extern "C" {
    fn latestFrame(pid: i32, wid: u32) -> *mut c_char;
    fn stopFrames();
    fn free(p: *mut c_void);
    fn watchUI(pid: i32, flag: *mut bool) -> *mut c_void;
    fn waitUI(flag: *mut bool, seconds: f64);
    fn unwatchUI(obs: *mut c_void);
}

pub fn frame(pid: i32, id: u32) -> Result<String, String> {
    unsafe {
        let ptr = latestFrame(pid, id);
        if ptr.is_null() {
            return Err("no frame — check the Screen Recording permission and the window".into());
        }
        let data = CStr::from_ptr(ptr).to_string_lossy().into_owned();
        free(ptr.cast());
        Ok(data)
    }
}
pub fn stop() {
    unsafe { stopFrames() }
}

// The callback runs on the registering thread's run loop. Keep its flag stable until removal.
pub struct Watch {
    obs: *mut c_void,
    changed: Box<UnsafeCell<bool>>,
}
impl Watch {
    pub fn new(pid: i32) -> Self {
        let changed = Box::new(UnsafeCell::new(false));
        let obs = unsafe { watchUI(pid, changed.get()) };
        Self { obs, changed }
    }
    pub fn wait(&self, ms: u64) {
        if self.obs.is_null() {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            return;
        }
        unsafe {
            waitUI(self.changed.get(), ms as f64 / 1000.);
            if *self.changed.get() {
                *self.changed.get() = false;
                std::thread::sleep(std::time::Duration::from_millis(32));
            }
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe { unwatchUI(self.obs) }
    }
}
