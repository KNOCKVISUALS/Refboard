import AppKit
import ApplicationServices

let app = URL(fileURLWithPath: CommandLine.arguments[1])
let shots = CommandLine.arguments[2]
let id = "com.refboard.desktop"
let work = FileManager.default.temporaryDirectory.appendingPathComponent("refboard-check")
var failed = 0

func check(_ name: String, _ ok: Bool, _ detail: Any = "") {
    print(ok ? "ok      " : "FAILED  ", name, detail)
    if !ok {
        failed += 1
        print("::error::\(name) \(detail)")
    }
}

@discardableResult
func run(_ tool: String, _ args: [String], in dir: URL? = nil) -> Int32 {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: tool)
    p.arguments = args
    p.currentDirectoryURL = dir
    try! p.run()
    p.waitUntilExit()
    return p.terminationStatus
}

func board(_ name: String) -> String {
    let dir = work.appendingPathComponent(name)
    try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let json = """
    {"format":"refboard-board","formatVersion":1,"appVersion":"check","exportedAt":0,"assets":[],
     "board":{"id":"b1","name":"\(name)","items":[]}}
    """
    try! json.write(to: dir.appendingPathComponent("board.json"), atomically: true, encoding: .utf8)
    let file = work.appendingPathComponent(name + ".refb").path
    run("/usr/bin/zip", ["-q", file, "board.json"], in: dir)
    return file
}

func window(of id: String = id) -> (id: Int, frame: CGRect)? {
    guard let pid = NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.processIdentifier else { return nil }
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in all where w[kCGWindowOwnerPID as String] as? Int32 == pid && w[kCGWindowLayer as String] as? Int == 0 {
        let b = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
        if b.width > 200 { return (w[kCGWindowNumber as String] as! Int, b) }
    }
    return nil
}

func mouse(_ kind: CGEventType, _ p: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(40_000)
}

@discardableResult
func drag(_ a: CGPoint, _ d: CGVector, watching app: String? = nil) -> [CGPoint] {
    var seen: [CGPoint] = []
    mouse(.mouseMoved, CGPoint(x: a.x - 2, y: a.y + 2))
    mouse(.mouseMoved, a)
    usleep(500_000)
    mouse(.leftMouseDown, a)
    for i in 1...15 {
        mouse(.leftMouseDragged, CGPoint(x: a.x + d.dx * CGFloat(i) / 15, y: a.y + d.dy * CGFloat(i) / 15))
        if let app, i % 3 == 0, let w = window(of: app) { seen.append(w.frame.origin) }
    }
    mouse(.leftMouseUp, CGPoint(x: a.x + d.dx, y: a.y + d.dy))
    var (last, still) = (window(of: app ?? id)?.frame, 0)
    for _ in 0..<20 where still < 3 {
        usleep(500_000)
        let now = window(of: app ?? id)?.frame
        still = now == last ? still + 1 : 0
        last = now
    }
    return seen
}

func moves(_ app: String, grab: (CGRect) -> CGPoint) -> CGFloat {
    var miss: CGFloat = 0
    for d in [CGVector(dx: 80, dy: 0), CGVector(dx: 60, dy: -80), CGVector(dx: -50, dy: 40)] {
        let f = window(of: app)!.frame
        let way = drag(grab(f), d, watching: app)
        let g = window(of: app)!.frame
        miss = max(miss, abs(g.minX - f.minX - d.dx), abs(g.minY - f.minY - d.dy))
        print("         \(app) by \(d.dx), \(d.dy):", f.origin, "to", g.origin, "by way of", way)
    }
    return miss
}

func leavesEdge(_ app: String, grab: (CGRect) -> CGPoint) -> CGFloat {
    for _ in 0..<3 where abs(window(of: app)!.frame.minX) > 0.5 {
        let f = window(of: app)!.frame
        drag(grab(f), CGVector(dx: -f.minX, dy: 0))
    }
    let f = window(of: app)!.frame
    let way = drag(grab(f), CGVector(dx: 80, dy: 90), watching: app)
    let g = window(of: app)!.frame
    print("         \(app) from the edge by 80, 90:", f.origin, "to", g.origin, "by way of", way)
    return g.minX - f.minX
}

try? FileManager.default.removeItem(at: work)
try! FileManager.default.createDirectory(at: work, withIntermediateDirectories: true)
try! FileManager.default.createDirectory(atPath: shots, withIntermediateDirectories: true)

run("/usr/bin/open", ["-a", app.path, board("Cold start")])
sleep(8)
guard let first = window() else {
    print("::error::the app has no window")
    exit(1)
}
check("the app opens a window", true, "\(first.frame) on \(NSScreen.main!.frame.size)")
run("/usr/bin/open", ["-a", app.path, board("Warm start")])
sleep(3)
run("/usr/sbin/screencapture", ["-x", shots + "/screen.png"])

let shot = shots + "/window.png"
run("/usr/sbin/screencapture", ["-x", "-o", "-l\(first.id)", shot])
if let img = NSImage(contentsOfFile: shot)?.representations.first as? NSBitmapImageRep {
    let (w, h) = (img.pixelsWide, img.pixelsHigh)
    let alpha = { (x: Int, y: Int) in img.colorAt(x: x, y: y)?.alphaComponent ?? -1 }
    let corners = [alpha(0, 0), alpha(w - 1, 0), alpha(0, h - 1), alpha(w - 1, h - 1)]
    check("corners are rounded", corners.allSatisfy { $0 >= 0 && $0 < 0.2 } && alpha(w / 2, h / 2) > 0.9, corners)
} else {
    check("the window can be captured", false)
}

func attribute(_ element: AXUIElement, _ key: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &value) == .success else { return nil }
    return value
}

if AXIsProcessTrusted(), let pid = NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.processIdentifier {
    let process = AXUIElementCreateApplication(pid)
    if let main = attribute(process, kAXMainWindowAttribute) {
        let win = main as! AXUIElement
        let keys = [kAXCloseButtonAttribute, kAXMinimizeButtonAttribute, kAXZoomButtonAttribute]
        // check the entire button so the board title never covers it
        let buttons = keys.compactMap { key -> CGRect? in
            guard let value = attribute(win, key) else { return nil }
            let button = value as! AXUIElement
            guard let position = attribute(button, kAXPositionAttribute),
                  let size = attribute(button, kAXSizeAttribute) else { return nil }
            var origin = CGPoint.zero
            var extent = CGSize.zero
            guard AXValueGetValue(position as! AXValue, .cgPoint, &origin),
                  AXValueGetValue(size as! AXValue, .cgSize, &extent) else { return nil }
            return CGRect(origin: origin, size: extent)
        }
        let area = CGRect(origin: first.frame.origin, size: CGSize(width: 80, height: 40))
        check("close, minimize and zoom fit at the top left",
              buttons.count == 3 && buttons.allSatisfy { !$0.isEmpty && area.contains($0) }
              && buttons[0].maxX <= buttons[1].minX && buttons[1].maxX <= buttons[2].minX, buttons)
    } else {
        check("the main window is accessible", false)
    }
} else {
    print("Skipped native button positions. Accessibility access is unavailable.")
}

let grabBar = { (f: CGRect) in CGPoint(x: f.minX + 280, y: f.minY + 18) }
if CGPreflightPostEventAccess() {
    var f = window()!.frame
    drag(CGPoint(x: f.maxX - 1, y: f.midY), CGVector(dx: -320, dy: 0))
    var g = window()!.frame
    check("dragging the right edge resizes", abs(f.width - g.width - 320) < 12 && f.minX == g.minX, g)
    f = g
    drag(CGPoint(x: f.midX, y: f.minY + 1), CGVector(dx: 0, dy: 200))
    g = window()!.frame
    check("dragging the top edge resizes", abs(f.height - g.height - 200) < 12 && abs(f.maxY - g.maxY) < 2, g)
    check("dragging the top bar moves the window", moves(id, grab: grabBar) < 15)
    var worked: [CGFloat] = []
    for inset in [1, 3, 5, 7] as [CGFloat] where worked.isEmpty {
        f = window()!.frame
        drag(CGPoint(x: f.maxX - inset, y: f.maxY - inset), CGVector(dx: -40, dy: -40))
        g = window()!.frame
        if f.width - g.width > 25 && f.height - g.height > 25 { worked.append(inset) }
        print("         corner, \(inset) in:", f.size, "to", g.size)
    }
    check("dragging a corner resizes both ways", !worked.isEmpty, worked)
    run("/usr/sbin/screencapture", ["-x", shots + "/moved.png"])
} else {
    print("skipped  mouse checks: this machine does not let programs move the pointer")
}

if CGPreflightPostEventAccess() {
    let note = work.appendingPathComponent("note.txt")
    try! "hello".write(to: note, atomically: true, encoding: .utf8)
    run("/usr/bin/open", ["-a", "TextEdit", note.path])
    sleep(4)
    if window(of: "com.apple.TextEdit") != nil {
        let title = { (f: CGRect) in CGPoint(x: f.midX + 120, y: f.minY + 12) }
        print("         TextEdit missed by", moves("com.apple.TextEdit", grab: title))
        let apple = leavesEdge("com.apple.TextEdit", grab: title)
        NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.activate()
        sleep(1)
        let ours = leavesEdge(id, grab: grabBar)
        check("leaves the screen edge as easily as TextEdit", ours > apple - 15, "\(ours) against \(apple)")
    }
    NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first?.terminate()
}

NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.terminate()
sleep(4)
check("it quits when asked", NSRunningApplication.runningApplications(withBundleIdentifier: id).isEmpty)
let state = NSHomeDirectory() + "/Library/Application Support/\(id)/refboard-state.json"
let saved = (try? String(contentsOfFile: state, encoding: .utf8)) ?? ""
check("a board that started the app is there after quitting", saved.contains("Cold start"))
check("a board opened while running is there too", saved.contains("Warm start"))
exit(failed == 0 ? 0 : 1)
