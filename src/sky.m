// API riêng của SkyLight, kỹ thuật theo trycua/cua và Mars-CRM-Agent/OpenSkydive (đều MIT, xem THIRD_PARTY.md).
// dlsym: macOS bỏ symbol nào thì skyReady() = false ⇒ bên gọi dùng đường công khai.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <dlfcn.h>
#import <objc/message.h>

extern AXError _AXUIElementGetWindow(AXUIElementRef el, CGWindowID *out);

static void (*slPost)(pid_t, CGEventRef);
static void (*slAuth)(CGEventRef, id);
static void (*slWinLoc)(CGEventRef, double, double);
static int32_t (*slRecord)(const void *psn, const void *rec);
static uint32_t (*slConn)(void);
static int32_t (*slOwner)(uint32_t, uint32_t, uint32_t *);
static int32_t (*slPSN)(uint32_t, void *);

bool skyReady(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        void *h = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW);
        if (!h) return;
        slPost = dlsym(h, "SLEventPostToPid");
        slAuth = dlsym(h, "SLEventSetAuthenticationMessage");
        slWinLoc = dlsym(RTLD_DEFAULT, "CGEventSetWindowLocation");
        slRecord = dlsym(h, "SLPSPostEventRecordTo");
        slConn = dlsym(h, "SLSMainConnectionID");
        slOwner = dlsym(h, "SLSGetWindowOwner");
        slPSN = dlsym(h, "SLSGetConnectionPSN");
    });
    return slPost && slAuth && slWinLoc && slRecord && slConn && slOwner && slPSN;
}

uint32_t axWindowID(AXUIElementRef win) {
    CGWindowID id = 0;
    return _AXUIElementGetWindow(win, &id) == kAXErrorSuccess ? id : 0;
}

static bool sendRecord(uint32_t wid, uint8_t *rec) {
    uint32_t owner = 0, psn[2] = {0, 0};
    if (slOwner(slConn(), wid, &owner) || !owner || slPSN(owner, psn)) return false;
    rec[0x04] = 0xF8;
    memcpy(rec + 0x3C, &wid, 4);
    return slRecord(psn, rec) == 0;
}
static bool sendActive(uint32_t wid, bool on) {
    uint8_t r[0xF8] = {0};
    r[0x08] = 0x0D;             // NSEventTypeAppKitDefined
    r[0x8A] = on ? 0x01 : 0x02; // ApplicationActivated / ApplicationDeactivated
    return sendRecord(wid, r);
}
/// Riêng app đích tưởng nó đang active và `wid` là cửa sổ key; app đứng trước của user không đổi.
bool skyBegin(uint32_t wid) {
    if (!skyReady() || !wid || !sendActive(wid, true)) return false;
    usleep(120000); // app bỏ bản ghi kế nếu còn đang xử lý bản trước
    bool ok = true;
    for (uint8_t kind = 1; kind <= 2; kind++) {
        uint8_t r[0xF8] = {0};
        r[0x08] = kind; r[0x3A] = 0x10;
        memset(r + 0x20, 0xFF, 0x10);
        ok = sendRecord(wid, r) && ok;
    }
    usleep(50000);
    if (!ok) sendActive(wid, false);
    return ok;
}
void skyEnd(uint32_t wid) { sendActive(wid, false); }

// WindowServer (macOS 15+) chỉ cho phím giả vào Chromium khi event mang SLSEventAuthenticationMessage.
static void authenticate(CGEventRef ev, pid_t pid) {
    Class cls = NSClassFromString(@"SLSEventAuthenticationMessage");
    SEL sel = NSSelectorFromString(@"messageWithEventRecord:pid:version:");
    if (![cls respondsToSelector:sel]) return;
    // CGEvent = {CFRuntimeBase 16B, uint32, SLSEventRecord *} ⇒ con trỏ ở offset 24.
    void *rec = *(void **)((uint8_t *)ev + 24);
    if (!rec) return;
    id msg = ((id (*)(id, SEL, void *, int32_t, uint32_t))objc_msgSend)(cls, sel, rec, pid, 0);
    if (msg) slAuth(ev, msg);
}

void skyKey(pid_t pid, uint32_t wid, uint16_t code, uint64_t flags, const uint16_t *chars, size_t len) {
    @autoreleasepool {
        for (int down = 1; down >= 0; down--) {
            CGEventRef ev = CGEventCreateKeyboardEvent(NULL, code, down);
            if (!ev) return;
            CGEventSetFlags(ev, flags);
            if (len) CGEventKeyboardSetUnicodeString(ev, len, chars);
            CGEventSetIntegerValueField(ev, 51, wid);
            authenticate(ev, pid);
            slPost(pid, ev);
            CFRelease(ev);
            usleep(5000);
        }
    }
}

static bool mouse(pid_t pid, uint32_t wid, CGEventType type, CGPoint at, CGPoint local, int64_t clicks, int64_t phase, int64_t group) {
    CGEventRef ev = CGEventCreateMouseEvent(NULL, type, at, kCGMouseButtonLeft);
    if (!ev) return false;
    // 40 = pid đích (bộ lọc event giả của Chromium) · 51/91/92 = cửa sổ · 58 = nhóm click · 7 = subtype
    const int64_t f[][2] = {{0, phase}, {1, clicks}, {3, 0}, {7, 3}, {40, pid}, {51, wid}, {91, wid}, {92, wid}, {58, group}};
    for (size_t i = 0; i < sizeof(f) / sizeof(*f); i++) CGEventSetIntegerValueField(ev, (CGEventField)f[i][0], f[i][1]);
    CGEventSetFlags(ev, 0);
    slWinLoc(ev, local.x, local.y);
    slPost(pid, ev);
    CFRelease(ev);
    return true;
}
/// Cuộn `px` điểm (>0 xuống) tại (x,y) màn hình = (lx,ly) trong cửa sổ. Gọi giữa skyBegin/skyEnd.
void skyScroll(pid_t pid, uint32_t wid, double x, double y, double lx, double ly, int px) {
    CGPoint at = {x, y}, local = {lx, ly};
    mouse(pid, wid, kCGEventMouseMoved, at, local, 0, 2, 0);
    usleep(15000);
    while (px) {
        int step = MAX(-120, MIN(120, px));
        px -= step;
        CGEventRef ev = CGEventCreateScrollWheelEvent(NULL, kCGScrollEventUnitPixel, 1, -step);
        if (!ev) return;
        CGEventSetLocation(ev, at);
        const int64_t f[][2] = {{40, pid}, {51, wid}, {91, wid}, {92, wid}};
        for (size_t i = 0; i < sizeof(f) / sizeof(*f); i++) CGEventSetIntegerValueField(ev, (CGEventField)f[i][0], f[i][1]);
        slWinLoc(ev, local.x, local.y);
        slPost(pid, ev);
        CFRelease(ev);
        usleep(12000);
    }
}

/// Bấm trái vào cửa sổ app AppKit ở nền bằng API công khai. CGEvent trần tới nơi với windowNumber = 0 nên AppKit
/// bỏ; tạo qua NSEvent mới mang số cửa sổ. y lật theo màn hình chính vì cửa sổ thuộc tiến trình khác.
bool winClick(pid_t pid, uint32_t wid, double lx, double ly, int count) {
    @autoreleasepool {
        static NSInteger number = 1000;
        NSPoint at = NSMakePoint(lx, CGDisplayBounds(CGMainDisplayID()).size.height - ly);
        for (int i = 1; i <= count; i++) {
            number++;
            for (int up = 0; up < 2; up++) {
                CGEventRef ev = [NSEvent mouseEventWithType:up ? NSEventTypeLeftMouseUp : NSEventTypeLeftMouseDown location:at modifierFlags:0
                    timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:wid context:nil eventNumber:number clickCount:i pressure:up ? 0 : 1].CGEvent;
                if (!ev) return false;
                CGEventSetIntegerValueField(ev, 40, pid);
                CGEventSetIntegerValueField(ev, 91, wid);
                CGEventSetIntegerValueField(ev, 92, wid);
                CGEventPostToPid(pid, ev);
                usleep(20000);
            }
        }
        return true;
    }
}

/// Bấm trái tại (x,y) màn hình = (lx,ly) trong cửa sổ, không di chuột thật. Gọi giữa skyBegin/skyEnd.
bool skyClick(pid_t pid, uint32_t wid, double x, double y, double lx, double ly, int count) {
    CGPoint at = {x, y}, local = {lx, ly}, off = {-1, -1};
    int64_t group = clock_gettime_nsec_np(CLOCK_UPTIME_RAW) % 1000000000;
    if (!mouse(pid, wid, kCGEventMouseMoved, at, local, 0, 2, group)) return false;
    usleep(15000);
    // Cặp mồi ngoài khung: mở cổng "user activation" của Chromium mà không trúng phần tử nào.
    mouse(pid, wid, kCGEventLeftMouseDown, off, off, 1, 1, group);
    usleep(1000);
    mouse(pid, wid, kCGEventLeftMouseUp, off, off, 1, 2, group);
    usleep(100000);
    for (int i = 1; i <= count; i++) {
        mouse(pid, wid, kCGEventLeftMouseDown, at, local, i, 3, group);
        usleep(1000);
        mouse(pid, wid, kCGEventLeftMouseUp, at, local, i, 3, group);
        if (i < count) usleep(80000);
    }
    usleep(30000);
    return true;
}
