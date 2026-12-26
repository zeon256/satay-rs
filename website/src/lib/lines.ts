import * as stylex from "@stylexjs/stylex"
import { lines as styles } from "../styles/lines.styles"
import type { Span } from "./diff"
import { escapeHtml, tokenize, tokensToHtml, type Token } from "./highlight"

/** A line of code that can wrap without losing its indentation. */
export interface Line {
  text: string
  tokens: ReadonlyArray<Token>
  indent: number
  /** Everything after the indentation. */
  body: Span
}

/** Without a language, the text stays plain. */
export async function readLines(
  code: string,
  language?: string
): Promise<Line[]> {
  const lines = language
    ? await tokenize(language, code)
    : code
        .trimEnd()
        .split("\n")
        .map((text): Token[] => [{ tags: [], text }])
  return lines.map((tokens) => {
    const text = tokens.map((token) => token.text).join("")
    const indent = text.length - text.trimStart().length
    return { text, tokens, indent, body: { start: indent, end: text.length } }
  })
}

/** Value for `--narrow`: what turns this code's indentation into two characters. */
export function narrowing(lines: ReadonlyArray<Line>) {
  const indents = lines.flatMap(({ indent }) => (indent > 0 ? [indent] : []))
  return 2 / Math.min(...indents)
}

/** Lets a long line wrap where rustfmt would break it, not inside a name. */
const breakable = (text: string) =>
  escapeHtml(text)
    .replace(/::|\((?!\))/g, "$&<wbr>")
    .replace(/\.(?=\w|$)/g, "<wbr>.")

/** Part of a line as HTML. */
export function renderSpan({ tokens }: Line, { start, end }: Span) {
  let from = 0
  const inside = tokens.flatMap(({ tags, text }) => {
    const offset = from
    from += text.length
    const part = text.slice(
      Math.max(start - offset, 0),
      Math.max(end - offset, 0)
    )
    return part ? [{ tags, text: part }] : []
  })
  return tokensToHtml(inside, breakable)
}

const indentation = stylex.attrs(styles.indent).class

/** A whole line as HTML. `body` replaces what follows the indentation. */
export const renderLine = (
  line: Line,
  className: string | undefined,
  body = renderSpan(line, line.body)
) =>
  `<span class="${className}" style="--indent:${line.indent}"><span class="${indentation}">${" ".repeat(line.indent)}</span>${body}\n</span>`
