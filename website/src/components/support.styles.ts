import * as stylex from "@stylexjs/stylex"
import { at, color, font } from "../styles/tokens.stylex"

export const support = stylex.create({
  intro: {
    alignItems: "center",
    display: "grid",
    gap: "2.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
    marginBlockEnd: { default: "3.5rem", [at.lg]: "5rem" },
  },
  copy: { display: "grid", gap: "1.5rem" },
  terminal: {
    backgroundColor: color.raised,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    display: "grid",
    fontFamily: font.mono,
    fontSize: "1rem",
    gap: "0.75rem",
    lineHeight: 1.65,
    overflowWrap: "anywhere",
    padding: { default: "1.25rem", [at.md]: "2rem" },
  },
  error: { color: color.accentText, fontWeight: 600 },
  more: { marginBlockStart: "2.5rem" },
})
