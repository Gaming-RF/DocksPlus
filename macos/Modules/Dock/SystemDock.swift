// Hides the macOS Dock while ours is up (autohide + long delay) and restores the user's values on quit or next launch.

import AppKit

@MainActor
enum SystemDock {
    private static let domain = "com.apple.dock" as CFString
    private static let keys = ["autohide", "autohide-delay"]
    /// Our own defaults: the user's values from before we hid the Dock, present only while it is hidden.
    private static let savedKey = "SystemDockSaved"

    static func hide() {
        let ours = UserDefaults.standard
        if ours.dictionary(forKey: savedKey) == nil {
            var saved: [String: Any] = [:]
            for k in keys { saved[k] = CFPreferencesCopyAppValue(k as CFString, domain) ?? NSNull() }
            ours.set(saved.mapValues { $0 is NSNull ? "unset" : $0 }, forKey: savedKey)
        }
        write(["autohide": true, "autohide-delay": 1000.0])
    }

    static func restore() {
        let ours = UserDefaults.standard
        guard let saved = ours.dictionary(forKey: savedKey) else { return }
        write(saved.mapValues { ($0 as? String) == "unset" ? nil : $0 })
        ours.removeObject(forKey: savedKey)
    }

    /// At launch: a crash while ours was up left the Dock hidden; put the user's values back first.
    static func repairIfNeeded() {
        if UserDefaults.standard.dictionary(forKey: savedKey) != nil { restore() }
    }

    private static func write(_ values: [String: Any?]) {
        for (k, v) in values { CFPreferencesSetAppValue(k as CFString, v.map { $0 as CFPropertyList }, domain) }
        CFPreferencesAppSynchronize(domain)
        let kill = Process()
        kill.executableURL = URL(fileURLWithPath: "/usr/bin/killall")
        kill.arguments = ["Dock"] // launchd starts it again with the new values
        try? kill.run()
    }

    /// The apps pinned in the macOS Dock, as bundle ids: the platform's favourites for first-run seeding.
    static func pinnedApps() -> [String] {
        let tiles = CFPreferencesCopyAppValue("persistent-apps" as CFString, domain) as? [[String: Any]] ?? []
        return tiles.compactMap { ($0["tile-data"] as? [String: Any])?["bundle-identifier"] as? String }
    }
}
