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

func window() -> (id: Int, frame: CGRect)? {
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

func drag(_ a: CGPoint, _ d: CGVector) {
    mouse(.mouseMoved, CGPoint(x: a.x - 2, y: a.y + 2))
    mouse(.mouseMoved, a)
    usleep(500_000)
    mouse(.leftMouseDown, a)
    for i in 1...15 {
        mouse(.leftMouseDragged, CGPoint(x: a.x + d.dx * CGFloat(i) / 15, y: a.y + d.dy * CGFloat(i) / 15))
    }
    mouse(.leftMouseUp, CGPoint(x: a.x + d.dx, y: a.y + d.dy))
    sleep(1)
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

if CGPreflightPostEventAccess() {
    var f = window()!.frame
    drag(CGPoint(x: f.maxX - 1, y: f.midY), CGVector(dx: -120, dy: 0))
    var g = window()!.frame
    check("dragging the right edge resizes", abs(f.width - g.width - 120) < 12 && f.minX == g.minX, g)
    f = g
    drag(CGPoint(x: f.midX, y: f.minY + 1), CGVector(dx: 0, dy: 200))
    g = window()!.frame
    check("dragging the top edge resizes", abs(f.height - g.height - 200) < 12 && abs(f.maxY - g.maxY) < 2, g)
    // The free part of the top bar lies between the board's name and the buttons on the right.
    f = g
    for part in [0.36, 0.42, 0.48, 0.54] where window()!.frame.origin == f.origin {
        drag(CGPoint(x: f.minX + f.width * part, y: f.minY + 18), CGVector(dx: 80, dy: -90))
    }
    g = window()!.frame
    check("dragging the top bar moves the window", abs(g.minX - f.minX - 80) < 15 && abs(g.minY - f.minY + 90) < 15 && g.size == f.size, g)
    // The outermost pixels of a rounded corner are see-through, so not every spot has to work.
    var worked: [CGFloat] = []
    for inset in [1, 3, 5, 7] as [CGFloat] {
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

NSRunningApplication.runningApplications(withBundleIdentifier: id).first?.terminate()
sleep(4)
check("it quits when asked", NSRunningApplication.runningApplications(withBundleIdentifier: id).isEmpty)
let state = NSHomeDirectory() + "/Library/Application Support/\(id)/refboard-state.json"
let saved = (try? String(contentsOfFile: state, encoding: .utf8)) ?? ""
check("a board that started the app is there after quitting", saved.contains("Cold start"))
check("a board opened while running is there too", saved.contains("Warm start"))
exit(failed == 0 ? 0 : 1)
