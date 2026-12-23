#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <ImageIO/ImageIO.h>
#import <CoreVideo/CoreVideo.h>
#import <ApplicationServices/ApplicationServices.h>

// Serialized MCP calls. The capture queue only replaces the latest complete buffer.
@interface Frames : NSObject <SCStreamOutput, SCStreamDelegate>
@property(strong) SCStream *stream;
@property(strong) id pixels;
@property(strong) dispatch_semaphore_t ready;
@property BOOL failed;
@property NSTimeInterval deadline;
@end
@implementation Frames
- (void)stream:(SCStream *)s didStopWithError:(NSError *)error {
    self.failed = YES;
    dispatch_semaphore_signal(self.ready);
}
- (void)stream:(SCStream *)s didOutputSampleBuffer:(CMSampleBufferRef)b ofType:(SCStreamOutputType)t {
    if (!CMSampleBufferIsValid(b)) return;
    NSArray *items = (__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(b, false);
    NSNumber *status = items.firstObject[SCStreamFrameInfoStatus];
    CVPixelBufferRef pixels = CMSampleBufferGetImageBuffer(b);
    if (!pixels || !status || status.integerValue != SCFrameStatusComplete) return;
    BOOL first = !self.pixels;
    self.pixels = (__bridge id)pixels;
    if (first) dispatch_semaphore_signal(self.ready);
}
@end

static Frames *active;
static uint32_t windowID;
static pid_t owner;
static void stopLocked(void) {
    [active.stream stopCaptureWithCompletionHandler:nil];
    active.pixels = nil;
    active = nil;
}
void stopFrames(void) {
    @autoreleasepool { @synchronized(Frames.class) { stopLocked(); } }
}
static BOOL waitReady(dispatch_semaphore_t sem) {
    return dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, 2*NSEC_PER_SEC)) == 0;
}
static Frames *startFrames(pid_t pid, uint32_t wid) {
    dispatch_semaphore_t found = dispatch_semaphore_create(0);
    __block SCWindow *target = nil;
    [SCShareableContent getShareableContentExcludingDesktopWindows:YES onScreenWindowsOnly:NO
        completionHandler:^(SCShareableContent *c, NSError *err) {
            for (SCWindow *w in c.windows)
                if (w.windowID == wid && w.owningApplication.processID == pid) { target = w; break; }
            dispatch_semaphore_signal(found);
        }];
    if (!waitReady(found) || !target) return nil;
    SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:target];
    SCStreamConfiguration *cfg = [SCStreamConfiguration new];
    cfg.width = MAX(1, target.frame.size.width);
    cfg.height = MAX(1, target.frame.size.height);
    cfg.minimumFrameInterval = CMTimeMake(1, 30);
    cfg.pixelFormat = kCVPixelFormatType_32BGRA;
    cfg.queueDepth = 3;
    cfg.showsCursor = NO;
    Frames *f = [Frames new];
    f.ready = dispatch_semaphore_create(0);
    f.stream = [[SCStream alloc] initWithFilter:filter configuration:cfg delegate:f];
    if (![f.stream addStreamOutput:f type:SCStreamOutputTypeScreen
        sampleHandlerQueue:dispatch_queue_create("quietclick.capture", DISPATCH_QUEUE_SERIAL) error:nil]) return nil;
    [f.stream startCaptureWithCompletionHandler:^(NSError *err) {
        if (err) { f.failed = YES; dispatch_semaphore_signal(f.ready); }
    }];
    if (!waitReady(f.ready) || f.failed) {
        [f.stream stopCaptureWithCompletionHandler:nil];
        return nil;
    }
    return f;
}

// The provider owns the read lock until ImageIO releases the last image reference.
static void releasePixels(void *ctx, const void *bytes, size_t size) {
    CVPixelBufferRef buf = ctx;
    CVPixelBufferUnlockBaseAddress(buf, kCVPixelBufferLock_ReadOnly);
    CVPixelBufferRelease(buf);
}
static NSData *encodeJPEG(CVPixelBufferRef buf) {
    if (!buf || CVPixelBufferGetPixelFormatType(buf) != kCVPixelFormatType_32BGRA) return nil;
    if (CVPixelBufferLockBaseAddress(buf, kCVPixelBufferLock_ReadOnly)) return nil;
    size_t width = CVPixelBufferGetWidth(buf), height = CVPixelBufferGetHeight(buf);
    size_t stride = CVPixelBufferGetBytesPerRow(buf);
    CVPixelBufferRetain(buf);
    CGDataProviderRef provider = CGDataProviderCreateWithData(buf,
        CVPixelBufferGetBaseAddress(buf), stride * height, releasePixels);
    if (!provider) { releasePixels(buf, NULL, 0); return nil; }
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef image = CGImageCreate(width, height, 8, 32, stride, space,
        kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst, provider, NULL, false,
        kCGRenderingIntentDefault);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    if (!image) return nil;
    NSMutableData *result = [NSMutableData data];
    CGImageDestinationRef dest = CGImageDestinationCreateWithData(
        (__bridge CFMutableDataRef)result, CFSTR("public.jpeg"), 1, NULL);
    BOOL ok = NO;
    if (dest) {
        CGImageDestinationAddImage(dest, image, NULL);
        ok = CGImageDestinationFinalize(dest);
        CFRelease(dest);
    }
    CGImageRelease(image);
    return ok ? result : nil;
}
// Only one outstanding idle check per session, even at high request rates.
static void scheduleStop(Frames *session, NSTimeInterval delay) {
    __weak Frames *weakSession = session;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(delay * NSEC_PER_SEC)),
                   dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), ^{
        @autoreleasepool { @synchronized(Frames.class) {
            if (!active || active != weakSession) return;
            NSTimeInterval remaining = active.deadline - NSProcessInfo.processInfo.systemUptime;
            if (remaining > 0) scheduleStop(active, remaining);
            else stopLocked();
        } }
    });
}
char *latestFrame(pid_t pid, uint32_t wid) {
    @autoreleasepool { @synchronized(Frames.class) {
        if (active && (windowID != wid || owner != pid || active.failed)) stopLocked();
        if (!active) {
            active = startFrames(pid, wid);
            if (!active) return NULL;
            owner = pid;
            windowID = wid;
        }
        BOOL firstRequest = active.deadline == 0;
        active.deadline = NSProcessInfo.processInfo.systemUptime + 10;
        if (firstRequest) scheduleStop(active, 10);
        __attribute__((objc_precise_lifetime)) id snapshot = active.pixels;
        NSData *data = encodeJPEG((__bridge CVPixelBufferRef)snapshot);
        return data.length ? strdup([data base64EncodedStringWithOptions:0].UTF8String) : NULL;
    } }
}

static void changed(AXObserverRef observer, AXUIElementRef el, CFStringRef key, void *ctx) {
    *(bool *)ctx = true;
}
// Register before dispatching input so synchronous changes are queued too.
AXObserverRef watchUI(pid_t pid, bool *flag) {
    AXObserverRef obs = NULL;
    if (AXObserverCreate(pid, changed, &obs) != kAXErrorSuccess) return NULL;
    AXUIElementRef app = AXUIElementCreateApplication(pid);
    CFStringRef keys[] = { kAXFocusedUIElementChangedNotification, kAXWindowCreatedNotification,
        kAXValueChangedNotification, kAXSelectedChildrenChangedNotification, kAXLayoutChangedNotification,
        kAXFocusedWindowChangedNotification, kAXUIElementDestroyedNotification };
    for (size_t i=0; i<sizeof(keys)/sizeof(*keys); i++)
        AXObserverAddNotification(obs, app, keys[i], flag);
    CFRelease(app);
    CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(obs), kCFRunLoopDefaultMode);
    return obs;
}
void waitUI(bool *flag, double seconds) {
    double end = CFAbsoluteTimeGetCurrent() + seconds;
    while (!*flag && CFAbsoluteTimeGetCurrent() < end)
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, MAX(0, end-CFAbsoluteTimeGetCurrent()), true);
}
void unwatchUI(AXObserverRef obs) {
    if (!obs) return;
    CFRunLoopRemoveSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(obs), kCFRunLoopDefaultMode);
    CFRelease(obs);
}
