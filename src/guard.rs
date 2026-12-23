//! Rào an toàn cho trang có chống bot: gặp màn xác minh ⇒ DỪNG giao cho người (không bao giờ tự vượt),
//! và trên trang hay khoá tài khoản thì đi chậm — bị khoá tài khoản thường do thao tác dồn dập/đăng nhập lặp.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

// So trên chữ thường. Chỉ cụm đủ đặc thù để không dừng nhầm ở trang bình thường.
const CHALLENGE: &[&str] = &[
    "captcha", "i'm not a robot", "i am not a robot", "verify you are human", "verify you're human", "are you a robot",
    "checking your browser", "checking if the site connection is secure", "unusual activity", "unusual traffic",
    "suspicious activity", "verify it's you", "verify it’s you", "confirm it's you", "confirm it’s you",
    "security check", "too many attempts", "too many requests", "temporarily locked", "account has been locked",
    "two-step verification", "2-step verification", "enter the code", "verification code", "session expired", "sign in again",
    "tôi không phải là người máy", "không phải người máy", "xác minh bạn là người", "xác minh đó là bạn", "hoạt động bất thường",
    "hoạt động đáng ngờ", "lưu lượng truy cập bất thường", "mã xác minh", "xác thực 2 bước", "xác minh 2 bước",
    "quá nhiều lần thử", "tài khoản đã bị khoá", "tài khoản đã bị khóa", "phiên đăng nhập đã hết hạn", "đăng nhập lại",
];

/// Cụm chống bot/xác minh đầu tiên xuất hiện trong các đoạn chữ của cây UI.
pub fn challenge<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    for t in texts {
        let t = t.to_lowercase();
        if let Some(c) = CHALLENGE.iter().find(|c| t.contains(*c)) { return Some(c) }
    }
    None
}

/// Bấm vào thông báo ⇒ đưa `app` lên trước, qua notifier/ (build.sh cài app). `osascript display notification`
/// bị gán cho Script Editor (bấm = mở Script Editor) nên chỉ là đường lùi khi app chưa cài/chưa có quyền.
pub fn notify(title: &str, body: &str, app: &str) {
    let q = |s: &str| s.replace('\\', "").replace('"', "'");
    let exe = format!("{}/Applications/quietclick-notify.app/Contents/MacOS/quietclick-notify", std::env::var("HOME").unwrap_or_default());
    if std::path::Path::new(&exe).exists() {
        // Thoát 0 sau ~1 s khi đã gửi; ≠ 0 khi chưa có quyền ⇒ lùi về osascript. Quá 3 s thì thôi chờ.
        if let Ok(mut c) = std::process::Command::new(&exe).args([title, body, app])
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            let t = Instant::now();
            loop {
                match c.try_wait() { Ok(Some(st)) if st.success() => return, Ok(Some(_)) | Err(_) => break, Ok(None) if t.elapsed() > Duration::from_secs(3) => return, Ok(None) => std::thread::sleep(Duration::from_millis(50)) }
            }
        }
    }
    let _ = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &format!("display notification \"{}\" with title \"{}\" sound name \"Glass\"", q(body), q(title))]).output();
}

pub fn is_browser(name: &str) -> bool {
    let n = name.to_lowercase();
    ["google chrome", "chromium", "microsoft edge", "brave browser", "arc", "vivaldi", "opera", "safari", "firefox", "orion"].iter().any(|b| n.starts_with(b))
}

// Trang hay khoá/hạn chế tài khoản vì thao tác tự động. So theo từng nhãn tên miền ⇒ gồm cả google.com.vn, amazon.co.jp.
const RISKY: &[&str] = &[
    "facebook", "messenger", "instagram", "threads", "whatsapp", "tiktok", "youtube", "google", "twitter", "linkedin", "reddit",
    "discord", "telegram", "zalo", "pinterest", "snapchat", "quora", "shopee", "lazada", "tiki", "amazon", "ebay", "paypal",
    "upwork", "fiverr", "apple", "openai", "chatgpt", "claude", "anthropic",
];

/// Trang cần đi chậm? Không thấy trang nào hoặc không đọc được URL ⇒ có: thà chậm còn hơn mất tài khoản.
pub fn risky(urls: &[String]) -> bool {
    urls.is_empty() || urls.iter().any(|u| {
        let u = u.to_lowercase();
        let Some(rest) = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://")) else { return u.is_empty() };
        let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = auth.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("");
        host == "x.com" || host.ends_with(".x.com") || host == "t.me" || host.split('.').any(|l| RISKY.contains(&l))
    })
}

pub const GAP: Duration = Duration::from_millis(400);
pub const PER_MIN: usize = 40;

/// Phải chờ bao lâu nữa mới được thao tác tiếp: cách lần trước ≥ gap và ≤ per_min lần trong 60 s gần nhất.
pub fn pace(hist: &mut VecDeque<Instant>, now: Instant, gap: Duration, per_min: usize) -> Duration {
    while hist.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60)) { hist.pop_front(); }
    let by_gap = hist.back().map(|t| gap.saturating_sub(now.duration_since(*t))).unwrap_or_default();
    let by_rate = if hist.len() >= per_min { Duration::from_secs(60).saturating_sub(now.duration_since(hist[hist.len() - per_min])) } else { Duration::ZERO };
    by_gap.max(by_rate)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn nhan_dien_man_xac_minh() {
        assert_eq!(challenge(["Inbox", "Please verify you are human"]), Some("verify you are human"));
        assert_eq!(challenge(["Chúng tôi phát hiện hoạt động BẤT THƯỜNG"]), Some("hoạt động bất thường"));
        assert_eq!(challenge(["Nhập mã xác minh đã gửi tới điện thoại"]), Some("mã xác minh"));
        assert_eq!(challenge(["Google Search", "Gmail", "Images", "Settings"]), None);
        assert_eq!(challenge(Vec::<&str>::new()), None);
    }
    #[test] fn trinh_duyet() { assert!(is_browser("Google Chrome") && is_browser("Safari") && !is_browser("Slack") && !is_browser("TextEdit")); }
    #[test] fn trang_can_di_cham() {
        let r = |u: &str| risky(&[u.to_string()]);
        for u in ["https://www.facebook.com/x", "https://studio.youtube.com", "https://www.google.com.vn/?q=1", "https://x.com/a", "https://u@www.tiktok.com:443/", ""] { assert!(r(u), "{u}") }
        for u in ["http://localhost:39643/", "http://192.168.1.2:8080", "https://netflix.com/?u=facebook.com", "https://example.com/google", "chrome://settings", "file:///tmp/a.html"] { assert!(!r(u), "{u}") }
        assert!(risky(&[]));
        assert!(risky(&["http://localhost/".into(), "https://www.tiktok.com/".into()]));
    }
    #[test] fn nhip_do() {
        let t0 = Instant::now(); let mut h = VecDeque::new();
        assert_eq!(pace(&mut h, t0, GAP, 3), Duration::ZERO);
        h.push_back(t0);
        assert_eq!(pace(&mut h, t0 + Duration::from_millis(100), GAP, 3), Duration::from_millis(300));
        h.push_back(t0 + Duration::from_secs(1)); h.push_back(t0 + Duration::from_secs(2));
        // Đủ 3 lần/phút ⇒ chờ tới khi lần thứ nhất ra khỏi cửa sổ 60 s.
        assert_eq!(pace(&mut h, t0 + Duration::from_secs(10), GAP, 3), Duration::from_secs(50));
        // Hết 60 s ⇒ dọn lịch sử cũ, không phải chờ.
        assert_eq!(pace(&mut h, t0 + Duration::from_secs(70), GAP, 3), Duration::ZERO);
        assert!(h.is_empty());
    }
}
