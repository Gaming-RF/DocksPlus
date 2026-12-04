// Tiles module: ⌃⌥ + the catalog keys (catalog/tiles-actions.toml) place the focused window via tiles.place and AX.

import AppKit
import ApplicationServices
import Carbon.HIToolbox

@MainActor
final class TilesModule: MacModule {
    /// Our base modifiers; a catalog "Super+" adds ⌘ (e.g. move_left = ⌃⌥⌘←).
    static let base = controlKey | optionKey
    private var keys: [HotKey] = []
    /// Per window: where it was before the first snap (for restore) and the last action (for cycling).
    private var preSnap: [String: DPTileRect] = [:]
    private var last: [String: String] = [:]

    func start() {
        // Asks once; the hotkeys work as soon as Accessibility is allowed in System Settings.
        _ = AXIsProcessTrustedWithOptions([kAXTrustedCheckOptionPrompt.takeUnretainedValue(): true] as CFDictionary)
        for a in Catalog.entries("tiles-actions.toml", array: "action") {
            guard let id = a["id"], let key = a["key"], !key.isEmpty, let k = KeyName.parse(key) else { continue }
            if let hk = HotKey(keyCode: k.code, modifiers: TilesModule.base | k.mods, action: { [weak self] in self?.run(id) }) {
                keys.append(hk)
            } else {
                NSLog("DockPlus tiles: %@ is taken by another app", key)
            }
        }
        NSLog("DockPlus tiles: %d shortcuts, Accessibility %@", keys.count, AXIsProcessTrusted() ? "allowed" : "not allowed")
    }

    func stop() {
        keys.forEach { $0.unregister() }
        keys.removeAll()
    }

    func run(_ action: String) {
        guard AXIsProcessTrusted() else { NSLog("DockPlus tiles: %@ needs Accessibility (System Settings)", action); return }
        guard let win = Self.focusedWindow(), let rect = Self.frame(of: win) else { NSLog("DockPlus tiles: no focused window"); return }
        let key = Self.key(win)
        let screens = NSScreen.screens
        let monitors = screens.map { Self.topLeft($0.visibleFrame) }
        let centre = CGPoint(x: Double(rect.x) + Double(rect.w) / 2, y: Double(rect.y) + Double(rect.h) / 2)
        let monitor = monitors.firstIndex { m in
            CGRect(x: Double(m.x), y: Double(m.y), width: Double(m.w), height: Double(m.h)).contains(centre)
        } ?? 0
        guard let place = CoreStore.shared.call({
            try $0.tilesPlace(action: action, area: nil, window: rect, monitors: monitors, monitor: UInt32(monitor),
                              preSnap: preSnap[key], previous: last[key])
        }) ?? nil else { return }
        if action == "restore" {
            preSnap[key] = nil
            last[key] = nil
        } else {
            if preSnap[key] == nil { preSnap[key] = rect }
            last[key] = place.action
        }
        Self.setFrame(win, place.rect)
    }

    // MARK: AX helpers (global coordinates, top-left origin, points)

    private static func focusedWindow() -> AXUIElement? {
        let system = AXUIElementCreateSystemWide()
        var app: CFTypeRef?
        guard AXUIElementCopyAttributeValue(system, kAXFocusedApplicationAttribute as CFString, &app) == .success,
              let app else { return nil }
        var win: CFTypeRef?
        guard AXUIElementCopyAttributeValue(app as! AXUIElement, kAXFocusedWindowAttribute as CFString, &win) == .success,
              let win else { return nil }
        return (win as! AXUIElement)
    }

    private static func frame(of w: AXUIElement) -> DPTileRect? {
        var p = CGPoint.zero, s = CGSize.zero
        var v: CFTypeRef?
        guard AXUIElementCopyAttributeValue(w, kAXPositionAttribute as CFString, &v) == .success, let v,
              AXValueGetValue(v as! AXValue, .cgPoint, &p) else { return nil }
        var sv: CFTypeRef?
        guard AXUIElementCopyAttributeValue(w, kAXSizeAttribute as CFString, &sv) == .success, let sv,
              AXValueGetValue(sv as! AXValue, .cgSize, &s) else { return nil }
        return DPTileRect(x: Int64(p.x), y: Int64(p.y), w: Int64(s.width), h: Int64(s.height))
    }

    /// Size, position, size: a window that cannot grow past the old edge first gets moved, then sized again.
    private static func setFrame(_ w: AXUIElement, _ r: DPTileRect) {
        var p = CGPoint(x: Double(r.x), y: Double(r.y))
        var s = CGSize(width: Double(r.w), height: Double(r.h))
        guard let pv = AXValueCreate(.cgPoint, &p), let sv = AXValueCreate(.cgSize, &s) else { return }
        AXUIElementSetAttributeValue(w, kAXSizeAttribute as CFString, sv)
        AXUIElementSetAttributeValue(w, kAXPositionAttribute as CFString, pv)
        AXUIElementSetAttributeValue(w, kAXSizeAttribute as CFString, sv)
    }

    private static func key(_ w: AXUIElement) -> String {
        var pid: pid_t = 0
        AXUIElementGetPid(w, &pid)
        var t: CFTypeRef?
        AXUIElementCopyAttributeValue(w, kAXTitleAttribute as CFString, &t)
        return "\(pid):\(t as? String ?? "")"
    }

    /// AppKit frames are bottom-left based on the first screen; AX and the core use top-left.
    private static func topLeft(_ r: NSRect) -> DPTileRect {
        let h = NSScreen.screens.first?.frame.maxY ?? r.maxY
        return DPTileRect(x: Int64(r.minX), y: Int64(h - r.maxY), w: Int64(r.width), h: Int64(r.height))
    }
}
