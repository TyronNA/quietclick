// Synthetic input only. Exercise actual JPEG/base64, idle timer and stop code.
#import "../src/native.m"
#import <mach/mach.h>
#import <stdatomic.h>
static atomic_int live;
static atomic_bool busy[3];
static void releaseBytes(void *ref, const void *ptr) {
    if (!ref) free((void *)ptr); else atomic_store((atomic_bool *)ref,false);
    atomic_fetch_sub(&live,1);
}
static void report(const char *label) {
    task_vm_info_data_t info = {0};
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    if (task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count)) abort();
    printf("live buffers %d ",atomic_load(&live));
    printf("%s RSS %.2f footprint %.2f MiB\n", label, info.resident_size/1048576., info.phys_footprint/1048576.);
    fflush(stdout);
}
static void checkJPEG(const char *s) {
    NSData *data = [[NSData alloc] initWithBase64EncodedString:@(s) options:0];
    CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data,NULL);
    if (!source) abort();
    CGImageRef image = CGImageSourceCreateImageAtIndex(source,0,NULL);
    if (!image || CGImageGetWidth(image)!=1920 || CGImageGetHeight(image)!=1080) abort();
    uint8_t rgba[4]={0};
    CGColorSpaceRef rgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx = CGBitmapContextCreate(rgba,1,1,8,4,rgb,(CGBitmapInfo)kCGImageAlphaPremultipliedLast);
    CGContextDrawImage(ctx,CGRectMake(0,0,1,1),image);
    if (rgba[0]<220 || rgba[1]>25 || rgba[2]>25) abort();
    CGContextRelease(ctx);
    CGColorSpaceRelease(rgb);
    CGImageRelease(image);
    CFRelease(source);
}
int main(void) {
    int frames = getenv("FRAMES") ? atoi(getenv("FRAMES")) : 100;
    if (frames < 1 || frames > 10000) abort();
    BOOL pooled = getenv("POOL") != NULL;
    void *pool[3] = {0};
    if (pooled) for (int i=0;i<3;i++) pool[i]=malloc(1920*1080*4);
    report("start");
    for (int cycle=0; cycle<3; cycle++) {
        @autoreleasepool {
            active = [Frames new];
            owner = getpid();
            windowID = 42;
            double t = CFAbsoluteTimeGetCurrent();
            for (int i=0; i<frames; i++) @autoreleasepool {
                CVPixelBufferRef buf = NULL;
                if (pooled && atomic_exchange(&busy[i%3],true)) abort();
                void *bytes = pooled ? pool[i%3] : malloc(1920*1080*4);
                atomic_fetch_add(&live,1);
                if (CVPixelBufferCreateWithBytes(NULL,1920,1080,kCVPixelFormatType_32BGRA,bytes,1920*4,releaseBytes,pooled ? &busy[i%3] : NULL,NULL,&buf)) abort();
                CVPixelBufferLockBaseAddress(buf,0);
                memset(CVPixelBufferGetBaseAddress(buf),i+100,1920*1080*4);
                if (!i) {
                    uint32_t *pixel = CVPixelBufferGetBaseAddress(buf);
                    for (int j=0;j<1920*1080;j++) pixel[j]=0xffff0000;
                }
                CVPixelBufferUnlockBaseAddress(buf,0);
                active.pixels = (__bridge id)buf;
                CVPixelBufferRelease(buf);
                char *s = latestFrame(owner,windowID);
                if (!s) abort();
                if (!i) checkJPEG(s);
                free(s);
            }
            printf("%d frames %.2f ms/frame\n",frames,1000.0/frames*(CFAbsoluteTimeGetCurrent()-t));
            report("encoding");
            if (cycle < 2) stopFrames();
        }
        sleep(cycle < 2 ? 1 : 12);
        @synchronized(Frames.class) { if (active || atomic_load(&live)) abort(); }
        report(cycle < 2 ? "stop" : "auto-stop");
    }
    for (int i=0;i<3;i++) free(pool[i]);
}
