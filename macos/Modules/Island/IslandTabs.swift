// More island tabs: Keep Awake, Stats (cpu / memory), Shelf (drop files, drag out), Downloads, Colour Picker.

import AppKit
import SwiftUI
import UniformTypeIdentifiers

struct KeepAwakeTab: View {
    @ObservedObject private var awake = KeepAwake.shared

    var body: some View {
        HStack(spacing: DPTokens.Space.m) {
            Image(systemName: awake.on ? "cup.and.saucer.fill" : "cup.and.saucer").font(.system(size: 34))
            VStack(alignment: .leading) {
                Text(awake.on ? "Staying awake" : "Sleeps as usual").font(.headline)
                Text("The display and Mac stay on while this is on.").font(.caption).opacity(0.6)
            }
            Spacer()
            Toggle("", isOn: Binding(get: { awake.on }, set: { _ in awake.toggle() })).labelsHidden().toggleStyle(.switch)
        }
    }
}

struct StatsTab: View {
    @ObservedObject var model: IslandModel

    var body: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.m) {
            row("CPU", model.cpu.map { $0.usage / 100 }, model.cpu.map { "\(Int($0.usage.rounded()))%" })
            row("Memory", model.mem.map { Double($0.usedBytes) / Double(max($0.totalBytes, 1)) },
                model.mem.map { String(format: "%.1f of %.0f GB", Double($0.usedBytes) / 1e9, Double($0.totalBytes) / 1e9) })
            if let c = model.cpu {
                HStack(alignment: .bottom, spacing: 2) {
                    ForEach(Array(c.cores.enumerated()), id: \.offset) { _, v in
                        RoundedRectangle(cornerRadius: 2).fill(.white.opacity(0.7)).frame(height: max(2, 40 * v / 100))
                    }
                }
                .frame(height: 40, alignment: .bottom)
            }
        }
    }

    private func row(_ name: String, _ share: Double?, _ text: String?) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack { Text(name).font(.caption.weight(.semibold)); Spacer(); Text(text ?? "–").font(.caption).monospacedDigit() }
            Capsule().fill(.white.opacity(0.15)).frame(height: 6).overlay(alignment: .leading) {
                GeometryReader { g in Capsule().fill(.white).frame(width: g.size.width * min(max(share ?? 0, 0), 1)) }
            }
        }
    }
}

struct ShelfTab: View {
    @ObservedObject var model: IslandModel
    @State private var targeted = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if model.shelf.isEmpty {
                Text("Drop files here to keep them handy, then drag them out where they go.")
                    .opacity(0.6).frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            ScrollView {
                ForEach(model.shelf, id: \.path) { item in
                    HStack {
                        Image(nsImage: NSWorkspace.shared.icon(forFile: item.path)).resizable().frame(width: 18, height: 18)
                        Text(item.name).lineLimit(1)
                        Spacer()
                        Button { CoreStore.shared.call { try $0.shelfRemove(path: item.path) } } label: { Image(systemName: "xmark") }
                            .buttonStyle(.plain).opacity(0.6)
                    }
                    .onDrag { NSItemProvider(contentsOf: URL(fileURLWithPath: item.path)) ?? NSItemProvider() }
                }
            }
            if !model.shelf.isEmpty {
                Button("Clear shelf") { CoreStore.shared.call { try $0.shelfClear() } }.buttonStyle(.link).font(.caption)
            }
        }
        .background(RoundedRectangle(cornerRadius: 10).strokeBorder(.white.opacity(targeted ? 0.6 : 0), style: .init(lineWidth: 1.5, dash: [5])))
        .onDrop(of: [UTType.fileURL], isTargeted: $targeted) { providers in
            for p in providers {
                _ = p.loadObject(ofClass: URL.self) { url, _ in
                    guard let url else { return }
                    DispatchQueue.main.async { CoreStore.shared.call { try $0.shelfAdd(paths: [url.path]) } }
                }
            }
            return true
        }
    }
}

struct DownloadsTab: View {
    @ObservedObject var model: IslandModel

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if model.downloads.isEmpty { Text("Nothing in Downloads").opacity(0.6) }
            ForEach(model.downloads, id: \.path) { f in
                Button { NSWorkspace.shared.open(URL(fileURLWithPath: f.path)) } label: {
                    HStack {
                        Image(nsImage: NSWorkspace.shared.icon(forFile: f.path)).resizable().frame(width: 18, height: 18)
                        Text(f.name).lineLimit(1)
                        Spacer()
                        Text(f.partial ? "downloading…" : ByteCountFormatter.string(fromByteCount: Int64(f.bytes), countStyle: .file))
                            .font(.caption).opacity(0.6)
                    }
                }
                .buttonStyle(.plain)
                .onDrag { NSItemProvider(contentsOf: URL(fileURLWithPath: f.path)) ?? NSItemProvider() }
            }
        }
    }
}

struct ColourTab: View {
    @ObservedObject var model: IslandModel

    var body: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.m) {
            Button {
                NSColorSampler().show { c in
                    guard let c = c?.usingColorSpace(.sRGB) else { return }
                    let hex = String(format: "#%02X%02X%02X", Int(c.redComponent * 255), Int(c.greenComponent * 255), Int(c.blueComponent * 255))
                    ColourTab.copy(hex)
                    CoreStore.shared.call { try $0.colourAdd(hex: hex) }
                }
            } label: { Label("Pick a colour from the screen", systemImage: "eyedropper") }
            if !model.colours.isEmpty {
                Text("Recent · click copies").font(.caption).opacity(0.6)
                HStack(spacing: 6) {
                    ForEach(model.colours.prefix(10), id: \.self) { hex in
                        Button { ColourTab.copy(hex) } label: {
                            RoundedRectangle(cornerRadius: 6).fill(Color(hex: hex) ?? .gray).frame(width: 28, height: 28)
                        }
                        .buttonStyle(.plain)
                        .help(hex)
                    }
                }
            }
        }
    }

    static func copy(_ hex: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(hex, forType: .string)
    }
}
