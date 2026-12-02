// App entry: LSUIElement agent; Phase 1 shows the Timers menu bar item and a test window.

import SwiftUI

@main
struct DockPlusApp: App {
    @StateObject private var core = CoreStore.shared

    var body: some Scene {
        MenuBarExtra {
            TimersMenu().environmentObject(core)
        } label: {
            TimersBarLabel().environmentObject(core)
        }
        .menuBarExtraStyle(.window)

        Window("DockPlus Core Test", id: "core-test") {
            TimersMenu().environmentObject(core).frame(minWidth: 320, minHeight: 240)
        }
    }
}
