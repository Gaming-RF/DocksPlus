// Island drawing: closed pill (top activity or the time) and the open panel; tab bodies here and in IslandTabs.

import SwiftUI

struct IslandView: View {
    @ObservedObject var model: IslandModel
    @ObservedObject private var core = CoreStore.shared

    var body: some View {
        VStack(spacing: 0) {
            if model.open { panel } else { pill }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .background(UnevenRoundedRectangle(bottomLeadingRadius: model.open ? 22 : 12,
                                           bottomTrailingRadius: model.open ? 22 : 12).fill(.black))
        .foregroundStyle(.white)
        .onHover { model.hover($0) }
    }

    private var pill: some View {
        HStack(spacing: DPTokens.Space.s) {
            if let a = model.activities.first {
                Image(systemName: Self.symbol(a.icon)).font(.caption)
                Text(a.title).lineLimit(1)
                Spacer(minLength: 0)
                if let end = a.endsAtMs { countdown(end) }
            } else {
                Spacer()
                Text(core.now, format: .dateTime.hour().minute()).monospacedDigit().opacity(0.7)
                Spacer()
            }
        }
        .font(.system(size: 12, weight: .medium))
        .padding(.horizontal, DPTokens.Space.l)
        .frame(maxHeight: .infinity)
    }

    private var panel: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.m) {
            ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: DPTokens.Space.xs) {
                ForEach(model.tabs, id: \.self) { t in
                    Button { model.tab = t } label: {
                        Text(Self.title(t)).font(.caption.weight(.semibold))
                            .padding(.horizontal, 10).padding(.vertical, 4)
                            .background(Capsule().fill(model.tab == t ? Color.white.opacity(0.2) : .clear))
                    }
                    .buttonStyle(.plain)
                }
            } }
            Group {
                switch model.tab {
                case "timer": TimersMenu().padding(-DPTokens.Space.m)
                case "clipboard": clipboard
                case "notes": NoteEditor(model: model)
                case "keep_awake": KeepAwakeTab()
                case "stats": StatsTab(model: model)
                case "shelf": ShelfTab(model: model)
                case "downloads": DownloadsTab(model: model)
                case "color_picker": ColourTab(model: model)
                default: home
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .padding(.top, NSStatusBar.system.thickness)
        .padding([.horizontal, .bottom], DPTokens.Space.l)
    }

    private var home: some View {
        VStack(alignment: .leading, spacing: DPTokens.Space.s) {
            Text(core.now, format: .dateTime.weekday(.wide).day().month(.wide)).font(.headline)
            if model.activities.isEmpty {
                Text("Nothing running").foregroundStyle(.white.opacity(0.6))
            }
            ForEach(model.activities, id: \.id) { a in
                HStack {
                    Image(systemName: Self.symbol(a.icon))
                    Text(a.title)
                    Spacer()
                    if let end = a.endsAtMs { countdown(end) } else if let p = a.percent { Text("\(Int(p))%") }
                }
            }
        }
    }

    private var clipboard: some View {
        VStack(alignment: .leading, spacing: 6) {
            if model.clips.isEmpty { Text("Nothing copied yet").foregroundStyle(.white.opacity(0.6)) }
            ForEach(model.clips, id: \.id) { c in
                Button {
                    ModuleHost.shared.module("clipboard", as: ClipModule.self)?.use(c, into: nil)
                } label: {
                    Text(c.secret != nil ? "••••••" : c.title).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.plain)
            }
            Text("Click copies · ⌥⌘V opens the full history").font(.caption2).foregroundStyle(.white.opacity(0.5))
        }
    }

    private func countdown(_ endMs: Int64) -> some View {
        let left = max(0, Int((Double(endMs) / 1000 - core.now.timeIntervalSince1970).rounded(.up)))
        return Text(String(format: "%d:%02d", left / 60, left % 60)).monospacedDigit()
    }

    static func symbol(_ icon: String) -> String { Catalog.symbol(icon) }

    private static let titles = Catalog.names("island-tabs.toml", array: "tab")
    static func title(_ tab: String) -> String { titles[tab] ?? tab }
}

private struct NoteEditor: View {
    @ObservedObject var model: IslandModel
    @State private var text = ""

    var body: some View {
        TextEditor(text: $text)
            .font(.body)
            .scrollContentBackground(.hidden)
            .background(RoundedRectangle(cornerRadius: 8).fill(.white.opacity(0.08)))
            .onAppear { text = model.note?.body ?? "" }
            .onChange(of: text) { _, t in model.saveNote(t) }
    }
}
