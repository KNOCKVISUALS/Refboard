// Uses the finished app the way a person would: swift check.swift Refboard.app <folder for screenshots>
// It opens boards, moves and resizes the window, and quits. Meant for a build machine: it adds
// boards to the library of whoever runs it.
import AppKit

let app = URL(fileURLWithPath: CommandLine.arguments[1])
let shots = CommandLine.arguments[2]
let id = "com.refboard.desktop"
let work = FileManager.default.temporaryDirectory.appendingPathComponent("refboard-check")
var failed = 0

func check(_ name: String, _ ok: Bool, _ detail: Any = "") {
    print(ok ? "ok      " : "FAILED  ", name, detail)
    if !ok { failed += 1 }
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

/// Drags by `d` and returns where the window of `app` was along the way.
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
    sleep(1)
    return seen
}

/// Moves a window by its title area in several directions. Returns the largest miss in points.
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

/// Puts a window against the left edge of the screen, then drags it away at an angle. macOS may hold
/// it there, so this only says how far it came sideways.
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

// Started by a file, then handed another one while running.
run("/usr/bin/open", ["-a", app.path, board("Cold start")])
sleep(8)
guard let first = window() else {
    print("FAILED   the app has no window")
    exit(1)
}
check("the app opens a window", true, "\(first.frame) on \(NSScreen.main!.frame.size)")
run("/usr/bin/open", ["-a", app.path, board("Warm start")])
sleep(3)
run("/usr/sbin/screencapture", ["-x", shots + "/screen.png"])

// The window by itself, without its shadow: see-through corners, solid middle.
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

let grabBar = { (f: CGRect) in CGPoint(x: f.minX + 215, y: f.minY + 18) }
if CGPreflightPostEventAccess() {
    var f = window()!.frame
    drag(CGPoint(x: f.maxX - 1, y: f.midY), CGVector(dx: -320, dy: 0))
    var g = window()!.frame
    check("dragging the right edge resizes", abs(f.width - g.width - 320) < 12 && f.minX == g.minX, g)
    f = g
    drag(CGPoint(x: f.midX, y: f.minY + 1), CGVector(dx: 0, dy: 200))
    g = window()!.frame
    check("dragging the top edge resizes", abs(f.height - g.height - 200) < 12 && abs(f.maxY - g.maxY) < 2, g)
    // The free part of the top bar lies between the board's name and the buttons on the right.
    check("dragging the top bar moves the window", moves(id, grab: grabBar) < 15)
    // The outermost pixels of a rounded corner are see-through, so not every spot has to work.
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

// The same drags on one of Apple's own windows, to compare with.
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
