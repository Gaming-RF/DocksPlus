// Dock tool tiles (no core face): Shelf, Clipboard, Keep Awake, Color Picker, Mirror, Lock & Sleep; click opens a card.

import AVFoundation
import AppKit
import SwiftUI

enum DockTools {
    /// Tool tile id → icon name in catalog/icons.toml (names come from catalog/widgets.toml), like GNOME's tool-tiles.ts.
    static let icons = ["shelf": "shelf", "clipboard": "clipboard", "keep_awake": "keep_awake", "color_picker": "colour",
                        "mirror": "mirror", "lock_sleep": "lock_sleep"]
    static let names = Catalog.names("widgets.toml", array: "widget")
}

struct DockToolTile: View {
    let id: String
    @ObservedObject var tools: IslandModel
    @ObservedObject private var awake = KeepAwake.shared
    @State private var open = false

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 12).fill(.black.opacity(0.55))
            VStack(spacing: 2) {
                Image(systemName: Catalog.symbol(DockTools.icons[id] ?? id)).font(.system(size: 18)).foregroundStyle(.white)
                if let l = label { Text(l).font(.system(size: 8, weight: .semibold)).foregroundStyle(.white.opacity(0.8)) }
            }
        }
        .onTapGesture { if id == "keep_awake" { awake.toggle() } else { open = true } }
        .popover(isPresented: $open) {
            card.padding(DPTokens.Space.m).frame(width: 320, height: id == "lock_sleep" ? 120 : 240)
        }
    }

    private var label: String? {
        switch id {
        case "keep_awake": awake.on ? "On" : "Off"
        case "shelf": tools.shelf.isEmpty ? nil : "\(tools.shelf.count)"
        default: nil
        }
    }

    @ViewBuilder private var card: some View {
        switch id {
        case "shelf": ShelfTab(model: tools)
        case "clipboard": DockClipCard(tools: tools)
        case "color_picker": ColourTab(model: tools)
        case "mirror": MirrorView()
        case "lock_sleep":
            VStack(alignment: .leading, spacing: DPTokens.Space.s) {
                Button("Lock (display sleep)") { Self.pmset(["displaysleepnow"]) }
                Button("Sleep") { Self.pmset(["sleepnow"]) }
                Text("Lock asks for your password when “Require password” is on in Lock Screen settings.")
                    .font(.caption).foregroundStyle(.secondary)
            }
        default: KeepAwakeTab()
        }
    }

    private static func pmset(_ args: [String]) {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/pmset")
        p.arguments = args
        try? p.run()
    }
}

/// Clipboard card: the latest copies, click puts one back on the pasteboard.
private struct DockClipCard: View {
    @ObservedObject var tools: IslandModel

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if tools.clips.isEmpty { Text("Nothing copied yet").foregroundStyle(.secondary) }
            ForEach(tools.clips, id: \.id) { c in
                Button { ModuleHost.shared.module("clipboard", as: ClipModule.self)?.use(c, into: nil) } label: {
                    Text(c.secret != nil ? "••••••" : c.title).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.plain)
            }
            Spacer()
            Text("⌥⌘V opens the full history").font(.caption).foregroundStyle(.secondary)
        }
    }
}

/// Mirror: the front camera, only while the card is open (asks for camera access the first time).
struct MirrorView: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView {
        let v = NSView()
        v.wantsLayer = true
        guard let cam = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: cam) else {
            let l = NSTextField(labelWithString: "No camera found")
            l.frame = NSRect(x: 10, y: 10, width: 200, height: 20)
            v.addSubview(l)
            return v
        }
        let session = AVCaptureSession()
        session.addInput(input)
        let layer = AVCaptureVideoPreviewLayer(session: session)
        layer.videoGravity = .resizeAspectFill
        layer.setAffineTransform(CGAffineTransform(scaleX: -1, y: 1)) // a mirror, not a photo
        layer.autoresizingMask = [.layerWidthSizable, .layerHeightSizable]
        v.layer?.addSublayer(layer)
        context.coordinator.session = session
        DispatchQueue.global(qos: .userInitiated).async { session.startRunning() }
        return v
    }

    func updateNSView(_ v: NSView, context _: Context) { v.layer?.sublayers?.first?.frame = v.bounds }

    static func dismantleNSView(_: NSView, coordinator: Coordinator) { coordinator.session?.stopRunning() }

    func makeCoordinator() -> Coordinator { Coordinator() }

    final class Coordinator { var session: AVCaptureSession? }
}
