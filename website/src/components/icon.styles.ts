import * as stylex from "@stylexjs/stylex"
import { color } from "../styles/tokens.stylex"

export const icon = stylex.create({
  root: { flexShrink: 0 },
  accent: { fill: color.accent },
})
