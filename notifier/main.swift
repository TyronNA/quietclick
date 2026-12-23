// Thông báo "cần người" của quietclick, bấm vào ⇒ mở app trong userInfo. terminal-notifier (NSUserNotification)
// không còn chạy -execute trên macOS mới ⇒ UNUserNotificationCenter. Click đến khi app đã thoát thì macOS mở lại
// không kèm tham số và giao qua delegate ⇒ delegate phải gắn trong willFinishLaunching.
import AppKit
import UserNotifications

final class D: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    func applicationWillFinishLaunching(_ n: Notification) { UNUserNotificationCenter.current().delegate = self }
    func applicationDidFinishLaunching(_ n: Notification) {
        let a = CommandLine.arguments
        guard a.count >= 4 else { quit(after: 10); return }  // mở do click: chờ didReceive
        let c = UNUserNotificationCenter.current()
        c.requestAuthorization(options: [.alert, .sound]) { ok, err in
            guard ok else { FileHandle.standardError.write("no permission: \(String(describing: err))\n".data(using: .utf8)!); exit(3) }
            let m = UNMutableNotificationContent()
            m.title = a[1]; m.body = a[2]; m.sound = UNNotificationSound(named: UNNotificationSoundName("Glass"))
            m.userInfo = ["app": a[3]]; m.threadIdentifier = "quietclick"
            c.add(UNNotificationRequest(identifier: UUID().uuidString, content: m, trigger: nil)) { e in
                if let e { FileHandle.standardError.write("add: \(e)\n".data(using: .utf8)!); exit(4) }
                self.quit(after: 1)
            }
        }
    }
    func userNotificationCenter(_ c: UNUserNotificationCenter, willPresent n: UNNotification, withCompletionHandler h: @escaping (UNNotificationPresentationOptions) -> Void) { h([.banner, .sound, .list]) }
    func userNotificationCenter(_ c: UNUserNotificationCenter, didReceive r: UNNotificationResponse, withCompletionHandler h: @escaping () -> Void) {
        if let app = r.notification.request.content.userInfo["app"] as? String {
            let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/bin/open"); p.arguments = ["-a", app]; try? p.run(); p.waitUntilExit()
        }
        h(); quit(after: 0.3)
    }
    func quit(after s: Double) { DispatchQueue.main.asyncAfter(deadline: .now() + s) { NSApp.terminate(nil) } }
}
let app = NSApplication.shared; let d = D(); app.delegate = d; app.setActivationPolicy(.prohibited); app.run()
