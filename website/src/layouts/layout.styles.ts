import * as stylex from "@stylexjs/stylex"
import { color, font } from "../styles/tokens.stylex"

export const page = stylex.create({
  body: {
    backgroundColor: color.paper,
    color: color.ink,
    fontFamily: font.sans,
    fontSize: "1.0625rem",
    lineHeight: 1.55,
    WebkitFontSmoothing: "antialiased",
  },
  // The sticks on wide screens run past the page edges.
  main: { overflowX: "clip" },
  skip: {
    backgroundColor: color.accent,
    color: color.onAccent,
    fontWeight: 700,
    insetInlineStart: "1rem",
    paddingBlock: "0.75rem",
    paddingInline: "1rem",
    position: "fixed",
    top: { default: "-5rem", ":focus": "1rem" },
    zIndex: 20,
  },
})
