// アプリアイコンを作る: swift assets/make-icon.swift assets/AppIcon.icns
import AppKit

func draw(_ px: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let t = NSAffineTransform(); t.scale(by: CGFloat(px) / 1024); t.concat()
    let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    NSGradient(starting: NSColor(srgbRed: 0.16, green: 0.62, blue: 0.60, alpha: 1),
               ending: NSColor(srgbRed: 0.05, green: 0.27, blue: 0.36, alpha: 1))!.draw(in: tile, angle: -90)
    NSColor.white.setFill()
    NSBezierPath(roundedRect: NSRect(x: 352, y: 232, width: 320, height: 560), xRadius: 160, yRadius: 160).fill()
    // ホイールの位置に上下の矢印
    NSColor(srgbRed: 0.05, green: 0.33, blue: 0.40, alpha: 1).setStroke()
    let a = NSBezierPath(); a.lineWidth = 40; a.lineCapStyle = .round; a.lineJoinStyle = .round
    a.move(to: NSPoint(x: 512, y: 440)); a.line(to: NSPoint(x: 512, y: 700))
    a.move(to: NSPoint(x: 442, y: 630)); a.line(to: NSPoint(x: 512, y: 700)); a.line(to: NSPoint(x: 582, y: 630))
    a.move(to: NSPoint(x: 442, y: 510)); a.line(to: NSPoint(x: 512, y: 440)); a.line(to: NSPoint(x: 582, y: 510))
    a.stroke()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let out = CommandLine.arguments[1]
let dir = FileManager.default.temporaryDirectory.appendingPathComponent("\(UUID().uuidString).iconset")
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
for s in [16, 32, 128, 256, 512] {
    try draw(s).write(to: dir.appendingPathComponent("icon_\(s)x\(s).png"))
    try draw(s * 2).write(to: dir.appendingPathComponent("icon_\(s)x\(s)@2x.png"))
}
let p = try Process.run(URL(fileURLWithPath: "/usr/bin/iconutil"), arguments: ["-c", "icns", dir.path, "-o", out])
p.waitUntilExit()
try FileManager.default.removeItem(at: dir)
exit(p.terminationStatus)
