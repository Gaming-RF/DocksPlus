// Reads the bundled catalog/*.toml lists (copied into the app's Resources) so Swift loops over data, not code.

import Foundation

enum Catalog {
    /// Inline-table entries of one array (`action = [ { id = "…", key = "…" }, … ]`) as string fields.
    /// Enough TOML for the catalog's flat entries: string and number values; arrays are skipped.
    static func entries(_ file: String, array: String) -> [[String: String]] {
        guard let text = load(file) else { return [] }
        guard let start = text.range(of: "\n\(array) = [") ?? text.range(of: "\(array) = [") else { return [] }
        var out: [[String: String]] = []
        var rest = text[start.upperBound...]
        while let open = rest.firstIndex(where: { $0 == "{" || $0 == "]" }), rest[open] == "{" {
            guard let close = rest[open...].firstIndex(of: "}") else { break }
            out.append(fields(String(rest[rest.index(after: open)..<close])))
            rest = rest[rest.index(after: close)...]
        }
        return out
    }

    /// `key = ["a", "b"]` at top level, as a string list.
    static func strings(_ file: String, key: String) -> [String] {
        guard let text = load(file), let r = text.range(of: "\n\(key) = [") else { return [] }
        guard let end = text[r.upperBound...].firstIndex(of: "]") else { return [] }
        return quoted(String(text[r.upperBound..<end]))
    }

    /// SF Symbol for a logical icon name (catalog/icons.toml `name = { mac = "…", … }`).
    static func symbol(_ name: String) -> String { icons[name] ?? "circle.fill" }

    private static let icons: [String: String] = {
        var out: [String: String] = [:]
        for line in (load("icons.toml") ?? "").split(separator: "\n") {
            let parts = line.split(separator: "=", maxSplits: 1)
            guard parts.count == 2, let r = parts[1].range(of: "mac = \"") else { continue }
            let rest = parts[1][r.upperBound...]
            guard let end = rest.firstIndex(of: "\"") else { continue }
            out[parts[0].trimmingCharacters(in: .whitespaces)] = String(rest[..<end])
        }
        return out
    }()

    /// `name` of each entry in an array, by id (tab titles, widget names…).
    static func names(_ file: String, array: String) -> [String: String] {
        Dictionary(entries(file, array: array).compactMap { e in e["id"].map { ($0, e["name"] ?? $0) } },
                   uniquingKeysWith: { a, _ in a })
    }

    private static func load(_ file: String) -> String? {
        let url = Bundle.main.resourceURL?.appendingPathComponent("catalog/\(file)")
        return url.flatMap { try? String(contentsOf: $0, encoding: .utf8) }
    }

    private static func fields(_ body: String) -> [String: String] {
        var out: [String: String] = [:]
        let scanner = Scanner(string: body)
        scanner.charactersToBeSkipped = .whitespacesAndNewlines.union(CharacterSet(charactersIn: ","))
        while !scanner.isAtEnd {
            guard let key = scanner.scanUpToString("="), scanner.scanString("=") != nil else { break }
            let k = key.trimmingCharacters(in: .whitespaces)
            if scanner.scanString("\"") != nil {
                out[k] = scanner.scanUpToString("\"") ?? ""
                _ = scanner.scanString("\"")
            } else if scanner.scanString("[") != nil {
                _ = scanner.scanUpToString("]")
                _ = scanner.scanString("]")
            } else {
                out[k] = scanner.scanUpToCharacters(from: CharacterSet(charactersIn: ",}"))?
                    .trimmingCharacters(in: .whitespaces)
            }
        }
        return out
    }

    private static func quoted(_ s: String) -> [String] {
        s.components(separatedBy: "\"").enumerated().compactMap { $0.offset % 2 == 1 ? $0.element : nil }
    }
}
