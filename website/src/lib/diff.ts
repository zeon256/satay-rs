/** Offsets into one line. */
export interface Span {
  start: number
  end: number
}

/** `old` offsets are into the left line. The others are into the right one. */
export interface Edit extends Span {
  kind: "same" | "old" | "new"
}

/** One row of two programs set side by side. Lines are zero-based. */
export type Row =
  | { kind: "same"; left: number; right: number }
  /** Two versions of one line, and how to turn the left into the right. */
  | {
      kind: "edited"
      left: number
      right: number
      edits: ReadonlyArray<Edit>
    }
  /** Unrelated lines, or a line only one side has. */
  | { kind: "replaced"; left?: number; right?: number }

/** Lines sharing less than this are shown as unrelated. */
const RELATED = 0.7

/** A word or one punctuation mark, with the spaces before it. */
const PIECE = /\s*(?:\w+|[^\w\s])/g

/**
 * Pairs items of both lists, in order, for the highest total score. Items that
 * score 0 together are never paired, and ties go to the earliest pair.
 */
function pair(
  left: ReadonlyArray<string>,
  right: ReadonlyArray<string>,
  score: (left: string, right: string) => number
) {
  const width = right.length + 1
  const best = new Float64Array((left.length + 1) * width)

  for (let l = left.length - 1; l >= 0; l--) {
    for (let r = right.length - 1; r >= 0; r--) {
      const together = score(left[l]!, right[r]!)
      best[l * width + r] = Math.max(
        best[(l + 1) * width + r]!,
        best[l * width + r + 1]!,
        together && together + best[(l + 1) * width + r + 1]!
      )
    }
  }

  const pairs: Array<[left: number, right: number]> = []
  let l = 0
  let r = 0
  while (l < left.length && r < right.length) {
    const here = best[l * width + r]!
    const together = score(left[l]!, right[r]!)
    if (together && here === together + best[(l + 1) * width + r + 1]!)
      pairs.push([l++, r++])
    else if (here === best[(l + 1) * width + r]) l++
    else r++
  }
  return pairs
}

/**
 * How much of two lines is shared, from 0 to 1, or 0 if they're unrelated. An
 * identical line always beats a similar one.
 */
function scoreLines(left: string, right: string) {
  if (left === right) return 2
  const a = left.match(/\w+/g) ?? []
  const b = right.match(/\w+/g) ?? []
  if (a.length === 0 || b.length === 0) return 0
  const shared = pair(a, b, (x, y) => Number(x === y)).length
  const ratio = (2 * shared) / (a.length + b.length)
  return ratio < RELATED ? 0 : ratio
}

/** Words count for more than the punctuation around them. */
function scorePieces(left: string, right: string) {
  if (left.trim() !== right.trim()) return 0
  return /\w/.test(left) ? 2 : 1
}

function compareWords(left: string, right: string) {
  const a = left.match(PIECE) ?? []
  const b = right.match(PIECE) ?? []
  const edits: Edit[] = []
  const push = (kind: Edit["kind"], start: number, text: string) => {
    const last = edits.at(-1)
    const end = start + text.length
    if (last?.kind === kind && last.end === start) last.end = end
    else edits.push({ kind, start, end })
    return end
  }

  let l = 0
  let r = 0
  let leftEnd = 0
  let rightEnd = 0
  const upTo = (nextLeft: number, nextRight: number) => {
    while (l < nextLeft) leftEnd = push("old", leftEnd, a[l++]!)
    while (r < nextRight) rightEnd = push("new", rightEnd, b[r++]!)
  }
  for (const [nextLeft, nextRight] of pair(a, b, scorePieces)) {
    upTo(nextLeft, nextRight)
    leftEnd += a[l++]!.length
    rightEnd = push("same", rightEnd, b[r++]!)
  }
  upTo(a.length, b.length)
  return edits
}

/** Lines up two programs row by row. */
export function compareLines(
  left: ReadonlyArray<string>,
  right: ReadonlyArray<string>
) {
  const rows: Row[] = []
  let l = 0
  let r = 0
  // Lines without a partner share rows, so neither side has needless gaps.
  const upTo = (nextLeft: number, nextRight: number) => {
    while (l < nextLeft || r < nextRight) {
      rows.push({
        kind: "replaced",
        ...(l < nextLeft && { left: l++ }),
        ...(r < nextRight && { right: r++ }),
      })
    }
  }
  for (const [nextLeft, nextRight] of pair(left, right, scoreLines)) {
    upTo(nextLeft, nextRight)
    const lines = { left: l++, right: r++ }
    const before = left[lines.left]!
    const after = right[lines.right]!
    rows.push(
      before === after
        ? { kind: "same", ...lines }
        : { kind: "edited", ...lines, edits: compareWords(before, after) }
    )
  }
  upTo(left.length, right.length)
  return rows
}
