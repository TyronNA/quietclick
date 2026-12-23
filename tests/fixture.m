#import <AppKit/AppKit.h>
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(120,120,420,150)
            styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        w.title = @"QuietClick benchmark";
        NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(20,50,380,30)];
        [w.contentView addSubview:field];
        [w orderBack:nil];
        [NSApp run];
    }
}
