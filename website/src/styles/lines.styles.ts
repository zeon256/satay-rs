import * as stylex from "@stylexjs/stylex"
import { at } from "./tokens.stylex"

/** Characters a wrapped line hangs past its own indentation. */
const HANG = 2

/** For the HTML from src/lib/lines.ts. An ancestor sets `--narrow`. */
export const lines = stylex.create({
  pre: {
    fontSize: { default: "0.875rem", [at.md]: "0.9375rem" },
    lineHeight: 1.8,
    overflowWrap: "anywhere",
    overflowX: "visible",
    whiteSpace: "pre-wrap",
  },
  line: {
    display: "block",
    paddingInlineEnd: "0.75rem",
    paddingInlineStart: {
      default: `calc(0.75rem + (var(--indent) * var(--narrow) + ${HANG}) * 1ch)`,
      [at.md]: `calc(1.125rem + (var(--indent) + ${HANG}) * 1ch)`,
    },
    textIndent: {
      default: `calc((var(--indent) * var(--narrow) + ${HANG}) * -1ch)`,
      [at.md]: `calc((var(--indent) + ${HANG}) * -1ch)`,
    },
  },
  // Phones indent by two characters, which leaves more room for the code.
  indent: {
    fontSize: { default: "calc(var(--narrow) * 1em)", [at.md]: "1em" },
  },
})
