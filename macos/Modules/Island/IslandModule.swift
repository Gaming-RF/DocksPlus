// Island module: borderless panel over the menu bar centre (the notch when there is one); opens into tabs on hover.

import AppKit
import Combine
import SwiftUI

@MainActor
final class IslandModule: MacModule {
    private var panel: IslandPanel?
    private let model = IslandModel()
    private var bag: Set<AnyCancellable> = []

    func start() {
        CoreStore.shared.tickHolds += 1
        model.load()
        CoreStore.shared.events.sink { [weak self] in self?.model.on($0) }.store(in: &bag)
        let p = IslandPanel(model: model)
        panel = p
        model.$open.removeDuplicates().sink { [weak p] in p?.place(open: $0) }.store(in: &bag)
        NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification)
            .sink { [weak self] _ in self?.panel?.place(open: self?.model.open ?? false) }.store(in: &bag)
        p.place(open: false)
        p.orderFrontRegardless()
    }

    func stop() {
        CoreStore.shared.tickHolds -= 1
        model.unload()
        bag.removeAll()
        panel?.close()
        panel = nil
    }
}

@MainActor
final class IslandPanel: NSPanel {
    static let closed = CGSize(width: 220, height: 0) // height: the menu bar's
    static let opened = CGSize(width: 520, height: 260)

    init(model: IslandModel) {
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = NSWindow.Level(rawValue: NSWindow.Level.mainMenu.rawValue + 1)
        collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        isReleasedWhenClosed = false
        contentView = NSHostingView(rootView: IslandView(model: model))
    }

    override var canBecomeKey: Bool { true } // Notes takes typing

    /// Top centre of the main screen; on a notched screen the closed pill is as wide as the notch plus wings.
    func place(open: Bool) {
        guard let screen = NSScreen.screens.first else { return }
        let bar = max(screen.frame.maxY - screen.visibleFrame.maxY, NSStatusBar.system.thickness)
        var size = open ? IslandPanel.opened : CGSize(width: IslandPanel.closed.width, height: bar)
        if !open, let l = screen.auxiliaryTopLeftArea, let r = screen.auxiliaryTopRightArea {
            size.width = max(size.width, screen.frame.width - l.width - r.width + 120)
        }
        let frame = NSRect(x: screen.frame.midX - size.width / 2, y: screen.frame.maxY - size.height,
                           width: size.width, height: size.height)
        NSAnimationContext.runAnimationGroup { ctx in
            ctx.duration = 0.22
            ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.2, 1.05)
            animator().setFrame(frame, display: true)
        }
        if !open, isKeyWindow { resignKey() }
    }
}
