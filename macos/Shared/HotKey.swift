// Global hotkeys through Carbon RegisterEventHotKey: works without Accessibility or Input Monitoring.

import AppKit
import Carbon.HIToolbox

@MainActor
final class HotKey {
    private static var handlers: [UInt32: () -> Void] = [:]
    private static var nextId: UInt32 = 1
    private static var installed = false

    private var ref: EventHotKeyRef?
    private let id: UInt32

    /// `keyCode`: kVK_* virtual key; `modifiers`: Carbon flags (cmdKey, optionKey, controlKey, shiftKey).
    /// Nil when another app already owns the combination.
    init?(keyCode: Int, modifiers: Int, action: @escaping () -> Void) {
        HotKey.installHandler()
        id = HotKey.nextId
        HotKey.nextId += 1
        let hk = EventHotKeyID(signature: OSType(0x4450_4B59), id: id) // 'DPKY'
        let status = RegisterEventHotKey(UInt32(keyCode), UInt32(modifiers), hk, GetApplicationEventTarget(), 0, &ref)
        guard status == noErr else { return nil }
        HotKey.handlers[id] = action
    }

    func unregister() {
        if let ref { UnregisterEventHotKey(ref) }
        ref = nil
        HotKey.handlers[id] = nil
    }

    private static func installHandler() {
        guard !installed else { return }
        installed = true
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
            var hk = EventHotKeyID()
            GetEventParameter(event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID),
                              nil, MemoryLayout<EventHotKeyID>.size, nil, &hk)
            let id = hk.id
            DispatchQueue.main.async { MainActor.assumeIsolated { HotKey.handlers[id]?() } }
            return noErr
        }, 1, &spec, nil, nil)
    }
}

/// Catalog key names (catalog/tiles-actions.toml: "Left", "Shift+C", "Return", "=") to a key code + Carbon modifiers.
enum KeyName {
    static func parse(_ name: String) -> (code: Int, mods: Int)? {
        var mods = 0
        var parts = name.split(separator: "+").map(String.init)
        guard let key = parts.popLast() else { return nil }
        for p in parts {
            switch p {
            case "Shift": mods |= shiftKey
            case "Super": mods |= cmdKey
            case "Ctrl": mods |= controlKey
            case "Alt": mods |= optionKey
            default: return nil
            }
        }
        guard let code = code(key) else { return nil }
        return (code, mods)
    }

    private static func code(_ k: String) -> Int? {
        let named: [String: Int] = [
            "Left": kVK_LeftArrow, "Right": kVK_RightArrow, "Up": kVK_UpArrow, "Down": kVK_DownArrow,
            "Return": kVK_Return, "BackSpace": kVK_Delete, "Space": kVK_Space, "Tab": kVK_Tab,
            "=": kVK_ANSI_Equal, "-": kVK_ANSI_Minus,
        ]
        if let c = named[k] { return c }
        let letters: [Character: Int] = [
            "A": kVK_ANSI_A, "B": kVK_ANSI_B, "C": kVK_ANSI_C, "D": kVK_ANSI_D, "E": kVK_ANSI_E, "F": kVK_ANSI_F,
            "G": kVK_ANSI_G, "H": kVK_ANSI_H, "I": kVK_ANSI_I, "J": kVK_ANSI_J, "K": kVK_ANSI_K, "L": kVK_ANSI_L,
            "M": kVK_ANSI_M, "N": kVK_ANSI_N, "O": kVK_ANSI_O, "P": kVK_ANSI_P, "Q": kVK_ANSI_Q, "R": kVK_ANSI_R,
            "S": kVK_ANSI_S, "T": kVK_ANSI_T, "U": kVK_ANSI_U, "V": kVK_ANSI_V, "W": kVK_ANSI_W, "X": kVK_ANSI_X,
            "Y": kVK_ANSI_Y, "Z": kVK_ANSI_Z,
        ]
        return k.count == 1 ? letters[Character(k.uppercased())] : nil
    }
}
