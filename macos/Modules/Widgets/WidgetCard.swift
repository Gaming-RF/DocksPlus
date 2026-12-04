// One widget card: borderless window at desktop-icon level + 1 (under app windows), glass background, draggable.

import AppKit
import SwiftUI

@MainActor
final class WidgetCard: NSWindow {
    private weak var module: WidgetsModule?
    private let instanceId: String
    private let holder = FaceHolder()
    private var placing = false

    init(module: WidgetsModule, id: String) {
        self.module = module
        instanceId = id
        super.init(contentRect: .zero, styleMask: [.borderless], backing: .buffered, defer: false)
        level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopIconWindow)) + 1)
        collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        isMovableByWindowBackground = true
        isReleasedWhenClosed = false
        contentView = NSHostingView(rootView: CardView(holder: holder, module: module, id: id))
        NotificationCenter.default.addObserver(forName: NSWindow.didMoveNotification, object: self, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.didMove() }
        }
        orderFront(nil)
    }

    /// Instance x/y are pixels from the top-left of the (first) screen.
    func place(_ inst: DPWidgetInstance) {
        guard let screen = NSScreen.screens.first else { return }
        let size: CGSize = switch inst.size {
        case "M": DPTokens.WidgetSize.M
        case "L": DPTokens.WidgetSize.L
        case "XL": DPTokens.WidgetSize.XL
        default: DPTokens.WidgetSize.S
        }
        let f = screen.frame
        placing = true
        setFrame(NSRect(x: f.minX + CGFloat(inst.x), y: f.maxY - CGFloat(inst.y) - size.height,
                        width: size.width, height: size.height), display: true)
        placing = false
    }

    func show(_ face: DPWidgetFace?) { holder.face = face }

    private func didMove() {
        guard !placing, let screen = NSScreen.screens.first else { return }
        let f = screen.frame
        module?.moved(instanceId, to: CGPoint(x: frame.minX - f.minX, y: f.maxY - frame.maxY))
    }
}

@MainActor
private final class FaceHolder: ObservableObject {
    @Published var face: DPWidgetFace?
}

private struct CardView: View {
    @ObservedObject var holder: FaceHolder
    weak var module: WidgetsModule?
    let id: String

    var body: some View {
        ZStack {
            if let bg = holder.face?.palette.flatMap({ Color(hex: $0.bg) }) {
                RoundedRectangle(cornerRadius: DPTokens.Radius.card).fill(bg)
            } else {
                RoundedRectangle(cornerRadius: DPTokens.Radius.card).fill(.ultraThinMaterial)
            }
            if let f = holder.face { WidgetFaceView(face: f) } else { ProgressView() }
        }
        .clipShape(RoundedRectangle(cornerRadius: DPTokens.Radius.card))
        .onTapGesture(count: 2) { module?.run(id) }
        .contextMenu {
            if let f = holder.face { Text(f.title.isEmpty ? f.widget : f.title) }
            ForEach(module?.sizes(id) ?? [], id: \.self) { s in
                Button("Size \(s)") { module?.resize(id, s) }.disabled(holder.face?.size == s)
            }
            Divider()
            Button("Remove Widget") { module?.remove(id) }
        }
    }
}
