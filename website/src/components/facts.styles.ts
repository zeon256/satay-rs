import * as stylex from "@stylexjs/stylex"
import { color } from "../styles/tokens.stylex"

export const facts = stylex.create({
  list: {
    display: "grid",
    gap: "2.5rem",
    gridTemplateColumns: "repeat(auto-fit, minmax(min(100%, 16rem), 1fr))",
  },
  item: {
    alignContent: "start",
    borderTopColor: color.ink,
    borderTopStyle: "solid",
    borderTopWidth: 4,
    display: "grid",
    gap: "0.625rem",
    paddingBlockStart: "1.5rem",
  },
  title: { marginBlockStart: "0.625rem" },
})
