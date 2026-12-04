// Draws one core WidgetFace (clock, figure, ring, bars, list, grid, image, text, unavailable), like the GNOME card.

import SwiftUI

struct WidgetFaceView: View {
    let face: DPWidgetFace
    /// Dock tile: no title, smaller type.
    var compact = false

    private var fg: Color { Color(hex: face.palette?.fg) ?? .white }
    private var dim: Color { Color(hex: face.palette?.dim) ?? .white.opacity(0.6) }
    private var accent: Color { Color(hex: face.palette?.accent) ?? Color(red: 0.04, green: 0.52, blue: 1) }
    private var small: Bool { compact || face.size == "S" }

    var body: some View {
        VStack(alignment: .leading, spacing: compact ? 1 : 4) {
            if !compact, !(face.kind == "clock" && small), !face.title.isEmpty {
                Text(face.title).font(.caption.weight(.semibold)).foregroundStyle(dim).lineLimit(1)
            }
            content
            Spacer(minLength: 0)
        }
        .foregroundStyle(fg)
        .padding(compact ? 4 : DPTokens.Space.m)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    @ViewBuilder
    private var content: some View {
        switch face.kind {
        case "clock":
            if ["analog", "numerals", "sky", "day_night", "modular"].contains(face.style) {
                AnalogClock(fg: fg, accent: accent).aspectRatio(1, contentMode: .fit).frame(maxWidth: .infinity)
            } else {
                Text(face.value).font(.system(size: compact ? 15 : (small ? 40 : 56), weight: .semibold)).monospacedDigit()
                    .minimumScaleFactor(0.4).lineLimit(1)
            }
            detail
        case "ring":
            ZStack {
                Circle().stroke(fg.opacity(0.15), lineWidth: compact ? 4 : 9)
                Circle().trim(from: 0, to: face.progress ?? 0).stroke(accent, style: .init(lineWidth: compact ? 4 : 9, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                Text(face.value).font(compact ? .caption2 : .headline).monospacedDigit().minimumScaleFactor(0.5)
            }
            .padding(compact ? 2 : 6)
            .frame(maxWidth: .infinity)
            if !compact { detail }
        case "bars":
            value(.headline)
            ForEach(Array(face.bars.enumerated()), id: \.offset) { i, v in
                if !compact, i < face.lines.count { Text(face.lines[i]).font(.caption2).foregroundStyle(dim).lineLimit(1) }
                bar(v)
            }
        case "grid":
            if face.cells.contains(where: { !$0.label.isEmpty }) { calendar } else { value(.headline); dots }
            detail
        case "image":
            if let path = face.image, let img = NSImage(contentsOfFile: path) {
                Image(nsImage: img).resizable().scaledToFill().clipShape(RoundedRectangle(cornerRadius: 10))
            }
        case "unavailable":
            detail
        default: // figure | text | list
            value(face.kind == "figure" ? .system(size: compact ? 15 : 34, weight: .semibold) : .headline)
            detail
            if !compact { ForEach(face.lines, id: \.self) { Text($0).font(.caption).foregroundStyle(dim).lineLimit(1) } }
            if face.kind == "figure", let p = face.progress { bar(p) }
        }
    }

    private func value(_ font: Font) -> some View {
        Text(face.value).font(font).monospacedDigit().lineLimit(compact ? 1 : 2).minimumScaleFactor(0.5)
    }

    @ViewBuilder private var detail: some View {
        if !face.detail.isEmpty {
            Text(face.detail).font(compact ? .system(size: 8) : .caption).foregroundStyle(dim).lineLimit(compact ? 1 : 2)
        }
    }

    private func bar(_ v: Double) -> some View {
        Capsule().fill(fg.opacity(0.15))
            .overlay(alignment: .leading) {
                GeometryReader { g in Capsule().fill(accent).frame(width: g.size.width * min(max(v, 0), 1)) }
            }
            .frame(height: compact ? 3 : 6)
    }

    private var calendar: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: max(Int(face.cols), 1)), spacing: 2) {
            ForEach(Array(face.cells.enumerated()), id: \.offset) { _, c in
                Text(c.label).font(.system(size: compact ? 6 : 11)).monospacedDigit()
                    .foregroundStyle(c.mark == 2 ? .white : (c.mark == 1 ? dim : fg))
                    .frame(maxWidth: .infinity)
                    .background(Circle().fill(c.mark == 2 ? accent : .clear))
            }
        }
    }

    private var dots: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: max(Int(face.cols), 1)), spacing: 2) {
            ForEach(Array(face.cells.enumerated()), id: \.offset) { _, c in
                Circle().fill(c.mark >= 2 ? accent : fg.opacity(c.mark == 1 ? 0.15 : 0.4)).aspectRatio(1, contentMode: .fit)
            }
        }
    }
}

/// Analog clock from the local time (the face only says which style), ticking each second.
private struct AnalogClock: View {
    let fg: Color
    let accent: Color

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { ctx in
            Canvas { g, size in
                let r = min(size.width, size.height) / 2
                let c = CGPoint(x: size.width / 2, y: size.height / 2)
                g.stroke(Path(ellipseIn: CGRect(x: c.x - r + 1, y: c.y - r + 1, width: r * 2 - 2, height: r * 2 - 2)), with: .color(fg.opacity(0.3)))
                let parts = Calendar.current.dateComponents([.hour, .minute, .second], from: ctx.date)
                let s = Double(parts.second ?? 0), m = Double(parts.minute ?? 0) + s / 60
                let h = Double((parts.hour ?? 0) % 12) + m / 60
                func hand(_ turn: Double, _ len: CGFloat, _ w: CGFloat, _ col: Color) {
                    let a: Double = turn * 2 * .pi - .pi / 2
                    var p = Path()
                    p.move(to: c)
                    p.addLine(to: CGPoint(x: c.x + CGFloat(Foundation.cos(a)) * r * len, y: c.y + CGFloat(Foundation.sin(a)) * r * len))
                    g.stroke(p, with: .color(col), style: .init(lineWidth: w, lineCap: .round))
                }
                hand(h / 12, 0.5, 3, fg)
                hand(m / 60, 0.75, 2, fg)
                hand(s / 60, 0.85, 1, accent)
            }
        }
    }
}

extension Color {
    /// "#rrggbb" or "#rrggbbaa" from the core's palettes.
    init?(hex: String?) {
        guard var h = hex, h.hasPrefix("#") else { return nil }
        h.removeFirst()
        guard h.count == 6 || h.count == 8, let v = UInt64(h, radix: 16) else { return nil }
        let a = h.count == 8 ? Double(v & 0xFF) / 255 : 1
        let rgb = h.count == 8 ? v >> 8 : v
        self.init(.sRGB, red: Double((rgb >> 16) & 0xFF) / 255, green: Double((rgb >> 8) & 0xFF) / 255,
                  blue: Double(rgb & 0xFF) / 255, opacity: a)
    }
}
