// App entry: LSUIElement agent with the Timers menu bar item, a test window, and Sparkle updates (feed in project.yml).

import Sparkle
import SwiftUI

@main
struct DockPlusApp: App {
    @StateObject private var core = CoreStore.shared
    /// Checks SUFeedURL on its own schedule; "Check for Updates…" sits in the Timers menu window.
    private let updater = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)

    var body: some Scene {
        MenuBarExtra {
            TimersMenu().environmentObject(core)
            Divider()
            Button("Check for Updates…") { updater.checkForUpdates(nil) }
        } label: {
            TimersBarLabel().environmentObject(core)
        }
        .menuBarExtraStyle(.window)

        Window("DockPlus Core Test", id: "core-test") {
            TimersMenu().environmentObject(core).frame(minWidth: 320, minHeight: 240)
        }
    }
}
