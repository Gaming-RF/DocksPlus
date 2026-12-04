// Dock module: borderless non-activating panel on the chosen screen edge, auto-hide by pointer polling, system Dock hidden.

import AppKit
import Combine
import SwiftUI

@MainActor
final class DockModule: MacModule {
    private let model = DockModel()
    private let tools = IslandModel()
    private var panel: NSPanel?
    private var bag: Set<AnyCancellable> = []
    private var poll: Timer?
    private var shown = true

    func start() {
        SystemDock.hide()
        model.start()
        tools.load()
        CoreStore.shared.events.sink { [weak self] in self?.tools.on($0) }.store(in: &bag)
        let p = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        p.level = .statusBar
        p.collectionBehavior = [.canJoinAllSpaces, .stationary, .fullScreenAuxiliary, .ignoresCycle]
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = false
        p.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: DockView(model: model, tools: tools))
        host.sizingOptions = [.intrinsicContentSize]
        p.contentView = host
        panel = p
        // Size follows the content (items, size, magnify); re-place whenever it changes.
        model.objectWillChange.sink { [weak self] in DispatchQueue.main.async { self?.place() } }.store(in: &bag)
        NotificationCenter.default.publisher(for: NSApplication.didChangeScreenParametersNotification)
            .sink { [weak self] _ in self?.place() }.store(in: &bag)
        poll = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.autohide() }
        }
        place()
        p.orderFrontRegardless()
    }

    func stop() {
        poll?.invalidate()
        bag.removeAll()
        model.stop()
        panel?.close()
        panel = nil
        SystemDock.restore()
    }

    private var edge: String { model.settings?.position ?? "bottom" }

    /// Hugs the edge of the main screen, centred; when hidden only a 1 px sliver stays on screen.
    private func place() {
        guard let p = panel, let screen = NSScreen.screens.first, let host = p.contentView else { return }
        let size = host.fittingSize
        let f = screen.frame
        let gap: CGFloat = shown ? 4 : -(edge == "bottom" ? size.height : size.width) + 1
        let origin: CGPoint = switch edge {
        case "left": CGPoint(x: f.minX + gap, y: f.midY - size.height / 2)
        case "right": CGPoint(x: f.maxX - size.width - gap, y: f.midY - size.height / 2)
        default: CGPoint(x: f.midX - size.width / 2, y: f.minY + gap)
        }
        p.setFrame(NSRect(origin: origin, size: size), display: true, animate: false)
    }

    /// Auto-hide: shows when the pointer touches the edge, hides once it leaves the dock (plus a margin).
    private func autohide() {
        guard let p = panel, let screen = NSScreen.screens.first else { return }
        guard model.settings?.autohide == true else {
            if !shown { shown = true; place() }
            return
        }
        let m = NSEvent.mouseLocation
        let f = screen.frame
        let atEdge = switch edge {
        case "left": m.x <= f.minX + 1
        case "right": m.x >= f.maxX - 1
        default: m.y <= f.minY + 1
        }
        let over = p.frame.insetBy(dx: -12, dy: -12).contains(m)
        let want = shown ? (over || atEdge) : atEdge
        if want != shown {
            shown = want
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.2
                place()
            }
        }
    }
}
