// Keep Awake: holds an IOPM "no idle sleep" assertion while the core's awake.state is on (island tab, menu item).

import Combine
import Foundation
import IOKit.pwr_mgt

@MainActor
final class KeepAwake: ObservableObject {
    static let shared = KeepAwake()

    @Published private(set) var on = false
    private var assertion: IOPMAssertionID = 0
    private var bag: AnyCancellable?

    func boot() {
        bag = CoreStore.shared.events.sink { [weak self] e in
            if case .awakeState(let s) = e { self?.apply(s.on) }
        }
        apply(CoreStore.shared.call { try $0.awakeState() }?.on ?? false)
    }

    func toggle() { CoreStore.shared.call { try $0.awakeSet(on: !on) } }

    private func apply(_ want: Bool) {
        on = want
        if want, assertion == 0 {
            IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleDisplaySleep as CFString,
                                        IOPMAssertionLevel(kIOPMAssertionLevelOn), "DockPlus Keep Awake" as CFString, &assertion)
        } else if !want, assertion != 0 {
            IOPMAssertionRelease(assertion)
            assertion = 0
        }
    }
}
