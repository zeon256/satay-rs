import * as stylex from "@stylexjs/stylex"
import { color, font } from "../styles/tokens.stylex"

export const code = stylex.create({
  frame: {
    backgroundColor: color.raised,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    color: color.ink,
    minWidth: 0,
    width: "100%",
  },
  bar: {
    alignItems: "center",
    borderBottomColor: color.line,
    borderBottomStyle: "solid",
    borderBottomWidth: 1,
    display: "flex",
    justifyContent: "space-between",
    minHeight: "calc(2.75rem + 1px)",
    paddingInlineStart: "1rem",
  },
  name: {
    fontFamily: font.mono,
    fontSize: "0.875rem",
    fontWeight: 600,
    overflowWrap: "anywhere",
  },
  copy: {
    alignItems: "center",
    alignSelf: "stretch",
    backgroundColor: { default: "transparent", ":hover": color.accentWash },
    borderStyle: "none",
    cursor: "pointer",
    display: "grid",
    flexShrink: 0,
    justifyItems: "center",
    width: "2.75rem",
  },
  icon: { gridArea: "1 / 1", height: 16, width: 16 },
  iconCopy: {
    opacity: { default: 1, ':is([data-copied="true"] *)': 0 },
  },
  iconDone: {
    opacity: { default: 0, ':is([data-copied="true"] *)': 1 },
  },
  pre: {
    fontFamily: font.mono,
    fontSize: "0.9375rem",
    fontWeight: 500,
    lineHeight: 1.7,
    overflowX: "auto",
    paddingBlock: "1rem",
    tabSize: 2,
  },
  line: { display: "block", minWidth: "max-content", paddingInline: "1rem" },
})
