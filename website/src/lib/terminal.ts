import * as stylex from "@stylexjs/stylex"
import { terminal as styles } from "../styles/terminal.styles"
import type { Span } from "./diff"
import { type Line, renderLine, renderSpan } from "./lines"

// Milliseconds.
const PAUSE = 400
const KEY = 40
const BUILD = 500
const TEST = 350

const PROMPT = "$ "
/** cargo prints a test's name first and this once the test is done. */
const RESULT = /ok$/

const classes = {
  output: stylex.attrs(styles.output).class,
  prompt: stylex.attrs(styles.prompt).class,
  command: stylex.attrs(styles.command).class,
}

/**
 * A command and what it prints, as HTML. Inside `data-run="playing"`, the
 * command types itself and its output follows one result at a time.
 */
export function renderRun(
  lines: ReadonlyArray<Line>,
  className: string | undefined
) {
  let time = PAUSE

  const command = (line: Line) => {
    const { end } = line.body
    const keys = end - PROMPT.length
    const typing = keys * KEY
    const timing = `--at:${time}ms;--keys:${keys};--typing:${typing}ms;--busy:${typing + BUILD}ms`
    time += typing + BUILD
    const typed = renderSpan(line, { start: PROMPT.length, end })
    return `${PROMPT}<span class="${classes.prompt}" style="${timing}"><span class="${classes.command}">${typed}</span></span>`
  }

  const output = (line: Line, span: Span) =>
    `<span class="${classes.output}" style="--at:${time}ms">${renderSpan(line, span)}</span>`

  return lines
    .map((line) => {
      const { text, body } = line
      if (!text) return renderLine(line, className)
      if (text.startsWith(PROMPT))
        return renderLine(line, className, command(line))

      const split = RESULT.exec(text)?.index ?? body.start
      const name =
        split > body.start ? output(line, { ...body, end: split }) : ""
      time += TEST
      const result = output(line, { ...body, start: split })
      return renderLine(line, className, name + result)
    })
    .join("")
}
