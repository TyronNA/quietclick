// App mẫu nằm ở nền cho tests/bg.py: 2 ô không focus, bảng đảo thứ tự được, vùng cuộn, vùng tự vẽ đếm click.
// Trạng thái ghi ra file argv[1] mỗi 50 ms; SIGUSR1 = đảo bảng.
#import <AppKit/AppKit.h>
#import <signal.h>
static volatile sig_atomic_t flip;
static void onFlip(int s) { flip = 1; }
@interface Pad : NSView
@property int clicks; @property NSPoint last;
@end
@implementation Pad
- (BOOL)acceptsFirstMouse:(NSEvent *)e { return YES; }
- (void)mouseDown:(NSEvent *)e { self.clicks++; self.last = [self convertPoint:e.locationInWindow fromView:nil]; }
- (void)drawRect:(NSRect)r { [NSColor.systemBlueColor set]; NSRectFill(self.bounds); }
@end
@interface D : NSObject <NSApplicationDelegate, NSTableViewDataSource>
@property NSMutableArray *rows;
@end
@implementation D
- (NSInteger)numberOfRowsInTableView:(NSTableView *)t { return self.rows.count; }
- (id)tableView:(NSTableView *)t objectValueForTableColumn:(NSTableColumn *)c row:(NSInteger)r { return self.rows[r]; }
@end
int main(int argc, char **argv) {
    @autoreleasepool {
        signal(SIGUSR1, onFlip);
        NSString *out = @(argv[1]);
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
        D *d = [D new]; NSApp.delegate = d; d.rows = [@[@"a.txt", @"b.txt", @"c.txt"] mutableCopy];
        NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(120, 120, 460, 420) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        w.title = @"quietclick bg"; NSView *v = w.contentView;
        NSTextField *f1 = [[NSTextField alloc] initWithFrame:NSMakeRect(20, 380, 200, 24)], *f2 = [[NSTextField alloc] initWithFrame:NSMakeRect(240, 380, 200, 24)];
        f1.accessibilityLabel = @"search"; f2.accessibilityLabel = @"message"; [v addSubview:f1]; [v addSubview:f2];
        NSScrollView *ts = [[NSScrollView alloc] initWithFrame:NSMakeRect(20, 250, 200, 110)];
        NSTableView *t = [[NSTableView alloc] initWithFrame:ts.bounds]; [t addTableColumn:[[NSTableColumn alloc] initWithIdentifier:@"n"]];
        t.dataSource = d; ts.documentView = t; [v addSubview:ts];
        NSScrollView *ss = [[NSScrollView alloc] initWithFrame:NSMakeRect(240, 250, 200, 110)]; ss.hasVerticalScroller = YES;
        NSTextView *tv = [[NSTextView alloc] initWithFrame:NSMakeRect(0, 0, 180, 110)]; NSMutableString *s = [NSMutableString new];
        for (int i = 0; i < 200; i++) [s appendFormat:@"dong %d\n", i];
        tv.string = s; tv.editable = NO; tv.accessibilityLabel = @"longtext"; ss.documentView = tv; [v addSubview:ss];
        Pad *p = [[Pad alloc] initWithFrame:NSMakeRect(20, 20, 420, 200)]; [v addSubview:p];
        [w orderBack:nil]; [w makeFirstResponder:nil];
        [NSTimer scheduledTimerWithTimeInterval:0.05 repeats:YES block:^(NSTimer *_) {
            if (flip) { flip = 0; d.rows = [[[d.rows reverseObjectEnumerator] allObjects] mutableCopy]; [t reloadData]; }
            NSInteger r = t.selectedRow;
            NSDictionary *j = @{@"f1": f1.stringValue, @"f2": f2.stringValue, @"sel": r < 0 ? @"" : d.rows[r], @"first": d.rows[0], @"scroll": @(ss.contentView.bounds.origin.y),
                @"clicks": @(p.clicks), @"x": @(p.last.x), @"y": @(p.last.y), @"active": @(NSApp.isActive)};
            [[NSJSONSerialization dataWithJSONObject:j options:0 error:nil] writeToFile:out atomically:YES];
        }];
        [NSApp run];
    }
}
