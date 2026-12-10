import Foundation

extension NuExtractQwenTokenizer {
    func encode(_ text: String) -> [Int32] {
        var pieces: [(scalars: ArraySlice<Unicode.Scalar>, id: Int32?)] = [(ArraySlice(Array(text.unicodeScalars)), nil)]
        for normalized in [false, true] {
            if normalized && normalizesToNFC {
                pieces = pieces.map { piece in piece.id != nil ? piece
                    : (ArraySlice(Array(String(String.UnicodeScalarView(piece.scalars)).precomposedStringWithCanonicalMapping.unicodeScalars)), nil) }
            }
            let pass = specials.filter { $0.normalized == normalized }
            pieces = pieces.flatMap { piece in piece.id != nil ? [piece] : split(piece.scalars, on: pass) }
        }
        var ids: [Int32] = []
        for (scalars, specialID) in pieces {
            if let specialID {
                ids.append(specialID)
                continue
            }
            guard !scalars.isEmpty else { continue }
            let segment = String(String.UnicodeScalarView(scalars))
            let bridged = segment as NSString
            for match in pretokenizer.matches(
                in: segment, range: NSRange(location: 0, length: bridged.length)) {
                ids.append(contentsOf: bpe(bridged.substring(with: match.range)))
            }
        }
        return ids
    }

    /// Splits `text` on `tokens`, leftmost match first and the longest match at
    /// a position (HF's leftmost-longest). An `lstrip` token also matches when
    /// only whitespace separates the position from it, and that whitespace is
    /// absorbed; an `rstrip` token absorbs the whitespace after it.
    private func split(_ text: ArraySlice<Unicode.Scalar>, on tokens: [AddedToken])
        -> [(scalars: ArraySlice<Unicode.Scalar>, id: Int32?)] {
        guard !tokens.isEmpty else { return [(text, nil)] }
        func matches(_ token: AddedToken, at index: Int) -> Bool {
            index + token.scalars.count <= text.endIndex
                && text[index..<(index + token.scalars.count)].elementsEqual(token.scalars)
        }
        // Candidates are looked up by first scalar instead of trying every token.
        let byFirst = Dictionary(grouping: tokens, by: { $0.scalars[0] })
        let lstripTokens = tokens.filter(\.lstrip)
        var output: [(scalars: ArraySlice<Unicode.Scalar>, id: Int32?)] = []
        var plainStart = text.startIndex, index = text.startIndex
        // Positions before this in the current whitespace run are known to
        // reach no lstrip token, so each run is scanned once, not per position.
        var noLstripBefore = text.startIndex
        while index < text.endIndex {
            var best: (end: Int, token: AddedToken)?
            for token in byFirst[text[index]] ?? [] where matches(token, at: index) {
                if best == nil || index + token.scalars.count > best!.end { best = (index + token.scalars.count, token) }
            }
            if !lstripTokens.isEmpty, index >= noLstripBefore, text[index].properties.isWhitespace {
                var runEnd = index
                while runEnd < text.endIndex, text[runEnd].properties.isWhitespace { runEnd += 1 }
                var found = false
                for tokenStart in index...runEnd {
                    for token in lstripTokens where matches(token, at: tokenStart) {
                        found = true
                        let end = tokenStart + token.scalars.count
                        if best == nil || end > best!.end { best = (end, token) }
                    }
                }
                if !found { noLstripBefore = runEnd }
            }
            guard case (var end, let token)? = best else { index += 1; continue }
            if token.rstrip { while end < text.endIndex && text[end].properties.isWhitespace { end += 1 } }
            output.append((text[plainStart..<index], nil))
            output.append((text[index..<end], token.id))
            index = end; plainStart = end
        }
        output.append((text[plainStart..<text.endIndex], nil))
        return output
    }

    private struct Pair: Hashable {
        let left: Int
        let right: Int
    }

    private func bpe(_ piece: String) -> [Int32] {
        var names: [String] = []
        var identifiers: [String: Int] = [:]
        func intern(_ name: String) -> Int {
            if let existing = identifiers[name] { return existing }
            let id = names.count
            names.append(name)
            identifiers[name] = id
            return id
        }

        var symbols = piece.utf8.map { intern(String(byteToCharacter[$0]!)) }
        guard symbols.count > 1 else {
            return symbols.compactMap { vocab[names[$0]] }
        }
        var rankCache: [Pair: Int?] = [:]
        func rank(_ pair: Pair) -> Int? {
            if let cached = rankCache[pair] { return cached }
            let value = mergeRanks["\(names[pair.left]) \(names[pair.right])"]
            rankCache[pair] = value
            return value
        }

        while symbols.count > 1 {
            var bestRank = Int.max
            var bestPair: Pair?
            for index in 0..<(symbols.count - 1) {
                let pair = Pair(left: symbols[index], right: symbols[index + 1])
                if let candidateRank = rank(pair), candidateRank < bestRank {
                    bestRank = candidateRank
                    bestPair = pair
                }
            }
            guard let bestPair else { break }
            let merged = intern(names[bestPair.left] + names[bestPair.right])
            var next: [Int] = []
            var index = 0
            while index < symbols.count {
                if index + 1 < symbols.count,
                   symbols[index] == bestPair.left,
                   symbols[index + 1] == bestPair.right {
                    next.append(merged)
                    index += 2
                } else {
                    next.append(symbols[index])
                    index += 1
                }
            }
            symbols = next
        }
        return symbols.compactMap { vocab[names[$0]] }
    }
}
