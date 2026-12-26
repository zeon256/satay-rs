import * as stylex from "@stylexjs/stylex"
import { at, color, font } from "../styles/tokens.stylex"

export const boundary = stylex.create({
  intro: {
    alignItems: "end",
    display: "grid",
    gap: "1.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
  },
  call: { marginBlockStart: { default: "2.5rem", [at.lg]: "4rem" } },
  steps: {
    borderColor: color.onAccent,
    borderStyle: "solid",
    borderWidth: 2,
  },
  // Your step has no background, so the section shows through the frame.
  step: {
    display: "grid",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 2fr)",
    },
  },
  satay: {
    backgroundColor: color.paper,
    color: color.ink,
    colorScheme: "dark",
  },
  intent: {
    alignItems: "center",
    display: "flex",
    gap: "1.5rem",
    paddingBlock: { default: "1.5rem 0", [at.lg]: "2rem" },
    paddingInline: { default: "1rem", [at.md]: "2rem" },
  },
  copy: { display: "grid", gap: "0.5rem" },
  code: {
    alignContent: "center",
    borderInlineStartColor: color.line,
    borderInlineStartStyle: "solid",
    borderInlineStartWidth: { default: 0, [at.lg]: 1 },
    paddingBlock: { default: "1rem 1.5rem", [at.lg]: "2rem" },
    paddingInline: { default: "1rem", [at.md]: "2rem" },
  },
  pre: {
    fontFamily: font.mono,
    fontSize: { default: "0.875rem", [at.md]: "1rem" },
    lineHeight: 1.7,
    overflowWrap: "anywhere",
    whiteSpace: "pre-wrap",
  },
  // Syntax colors are too faint on the accent.
  yourCode: {
    "--syntax-function": "currentColor",
    "--syntax-keyword": "currentColor",
    "--syntax-punctuation": "currentColor",
    fontWeight: 600,
  },
  // Lines too long for a phone wrap, indented deeper than the code inside them.
  line: { display: "block", paddingInlineStart: "6ch", textIndent: "-6ch" },
})
