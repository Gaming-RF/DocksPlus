// Clipboard module: polls NSPasteboard.changeCount every 250 ms into clipboard.add; ⌥⌘V opens the history panel.

import AppKit
import Carbon.HIToolbox

@MainActor
final class ClipModule: MacModule {
    private var timer: Timer?
    private var seen = NSPasteboard.general.changeCount
    private var hotKey: HotKey?
    private var panel: ClipPanel?
    /// Set while we write a pick back, so our own write is not recorded as a new copy.
    var ownChange: Int?

    func start() {
        seen = NSPasteboard.general.changeCount
        timer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.poll() }
        }
        hotKey = HotKey(keyCode: kVK_ANSI_V, modifiers: cmdKey | optionKey) { [weak self] in self?.toggle() }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        hotKey?.unregister()
        hotKey = nil
        panel?.close()
        panel = nil
    }

    func toggle() {
        if let p = panel, p.isVisible { p.close(); return }
        let p = panel ?? ClipPanel(module: self)
        panel = p
        p.present(previous: NSWorkspace.shared.frontmostApplication)
    }

    private func poll() {
        let pb = NSPasteboard.general
        guard pb.changeCount != seen else { return }
        seen = pb.changeCount
        if ownChange == seen { return }
        let types = (pb.types ?? []).map(\.rawValue)
        let text = pb.string(forType: .string)
        let html = pb.string(forType: .html)
        let files = (pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? [])
            .map(\.path)
        var png: String?
        if text == nil, files.isEmpty, let img = NSImage(pasteboard: pb), let tiff = img.tiffRepresentation,
           let data = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) {
            png = data.base64EncodedString()
        }
        guard text != nil || !files.isEmpty || png != nil else { return }
        // The core skips concealed types and password managers (catalog/clipboard.toml) by these two.
        let app = NSWorkspace.shared.frontmostApplication
        let source = app?.bundleIdentifier ?? app?.localizedName ?? ""
        CoreStore.shared.call {
            try $0.clipboardAdd(text: text, files: files, imagePngB64: png, html: html, types: types, sourceApp: source)
        }
    }

    /// Puts a history item back on the pasteboard and, with Accessibility allowed, pastes it into `target`.
    func use(_ item: DPClipItem, into target: NSRunningApplication?) {
        guard let used = CoreStore.shared.call({ try $0.clipboardUse(id: item.id) }) else { return }
        let pb = NSPasteboard.general
        pb.clearContents()
        if used.kind == "file", !used.files.isEmpty {
            pb.writeObjects(used.files.map { NSURL(fileURLWithPath: $0) })
        } else if used.kind == "image", let blob = used.blob, let img = NSImage(contentsOfFile: blob) {
            pb.writeObjects([img])
        } else {
            pb.setString(used.text, forType: .string)
            if let html = used.html { pb.setString(html, forType: .html) }
        }
        ownChange = pb.changeCount
        guard let target, AXIsProcessTrusted() else { return }
        target.activate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { ClipModule.pressPaste() }
    }

    private static func pressPaste() {
        let src = CGEventSource(stateID: .combinedSessionState)
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: src, virtualKey: CGKeyCode(kVK_ANSI_V), keyDown: down)
            e?.flags = .maskCommand
            e?.post(tap: .cghidEventTap)
        }
    }
}
