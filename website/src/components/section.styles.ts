import * as stylex from "@stylexjs/stylex"
import { color, space } from "../styles/tokens.stylex"

const EDGE = 128

export const section = stylex.create({
  base: {
    paddingBlockEnd: {
      default: space.section,
      ":has(+ section > [data-edge])": `calc(${space.section} / 2 + ${EDGE}px)`,
    },
    paddingBlockStart: space.section,
    position: "relative",
  },
  paper: { backgroundColor: color.paper, color: color.ink },
  invert: {
    backgroundColor: color.paper,
    color: color.ink,
    colorScheme: "dark",
  },
  accent: { backgroundColor: color.accent, color: color.onAccent },
  edge: {
    backgroundColor: color.paper,
    bottom: "100%",
    height: EDGE,
    insetInline: 0,
    maskImage: "var(--dither-edge)",
    maskSize: `32px ${EDGE}px`,
    pointerEvents: "none",
    position: "absolute",
  },
  edgeAccent: { backgroundColor: color.accent },
  inner: {
    marginInline: "auto",
    maxWidth: `calc(${space.page} + 2 * ${space.gutter})`,
    paddingInline: space.gutter,
  },
})
