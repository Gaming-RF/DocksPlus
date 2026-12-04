// App entry: LSUIElement agent with the Timers menu bar item, a test window, and Sparkle updates (feed in project.yml; left out of the no-Xcode dev build).

#if canImport(Sparkle)
import Sparkle
#endif
import SwiftUI

@main
struct DockPlusApp: App {
    /// Checks SUFeedURL on its own schedule; "Check for Updates…" sits in the Timers menu window.
    #if canImport(Sparkle)
    private let updater = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
    #endif

    var body: some Scene {
        MenuBarExtra {
            TimersMenu()
            #if canImport(Sparkle)
            Divider()
            Button("Check for Updates…") { updater.checkForUpdates(nil) }
            #endif
        } label: {
            TimersBarLabel()
        }
        .menuBarExtraStyle(.window)

        Window("DockPlus Core Test", id: "core-test") {
            TimersMenu().frame(minWidth: 320, minHeight: 240)
        }
    }
}
