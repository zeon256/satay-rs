import * as stylex from "@stylexjs/stylex"
import { at, color, font } from "../styles/tokens.stylex"

const STICK = 8
/** The `--flow-*` sprites hold this many frames, each as thick as the stick. */
const FRAMES = 96
const WAVE = 384

const flowRight = stylex.keyframes({
  from: { maskPosition: "0 0" },
  to: { maskPosition: `0 ${-FRAMES * STICK}px` },
})
const flowDown = stylex.keyframes({
  from: { maskPosition: "0 0" },
  to: { maskPosition: `${-FRAMES * STICK}px 0` },
})

export const extension = stylex.create({
  intro: {
    alignItems: "end",
    display: "grid",
    gap: "1.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
  },
  list: { marginBlock: { default: "2.5rem", [at.lg]: "4rem 3rem" } },
  item: {
    borderTopColor: color.line,
    borderTopStyle: "solid",
    borderTopWidth: 1,
    display: "grid",
    gap: { default: "1.25rem", [at.lg]: "1rem" },
    paddingBlock: { default: "2rem", [at.lg]: "2.25rem" },
  },
  skewer: {
    alignItems: "center",
    display: "grid",
    gap: { default: 0, [at.lg]: "2rem" },
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 4fr) minmax(0, 5fr) minmax(0, 4fr)",
    },
  },
  term: { color: color.muted, fontSize: "0.9375rem" },
  value: {
    fontFamily: font.mono,
    fontSize: { default: "1.125rem", [at.lg]: "1.25rem" },
    overflowWrap: "anywhere",
  },
  typed: { color: color.accentText, fontWeight: 600 },
  // The hint is a piece on a stick that points at what you get.
  piece: {
    textAlign: { default: "start", [at.lg]: "center" },
    paddingBlock: { default: "1.25rem 2.25rem", [at.lg]: 0 },
    paddingInlineStart: { default: "2rem", [at.lg]: 0 },
    position: "relative",
    "::before": {
      animationDuration: "1.6s",
      animationIterationCount: "infinite",
      animationName: { default: flowDown, [at.lg]: flowRight },
      animationPlayState: { default: "running", [at.still]: "paused" },
      animationTimingFunction: `steps(${FRAMES})`,
      backgroundColor: color.ink,
      clipPath: {
        default:
          "polygon(0 0, 100% 0, 100% calc(100% - 1.5rem), 50% 100%, 0 calc(100% - 1.5rem))",
        [at.lg]:
          "polygon(0 0, calc(100% - 2rem) 0, 100% 50%, calc(100% - 2rem) 100%, 0 100%)",
      },
      content: "''",
      height: { default: "auto", [at.lg]: STICK },
      insetBlockEnd: { default: "0.5rem", [at.lg]: "auto" },
      insetBlockStart: {
        default: "0.75rem",
        [at.lg]: `calc(50% + 0.75rem - ${STICK / 2}px)`,
      },
      insetInlineEnd: { default: "auto", [at.lg]: 0 },
      imageRendering: "pixelated",
      insetInlineStart: 0,
      maskImage: { default: "var(--flow-down)", [at.lg]: "var(--flow-right)" },
      maskSize: {
        default: `${FRAMES * STICK}px ${WAVE}px`,
        [at.lg]: `${WAVE}px ${FRAMES * STICK}px`,
      },
      position: "absolute",
      width: { default: STICK, [at.lg]: "auto" },
    },
  },
  hint: {
    backgroundColor: color.raised,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    fontFamily: font.mono,
    fontSize: "1.0625rem",
    lineHeight: 1.5,
    marginBlockStart: "0.25rem",
    marginInline: { default: 0, [at.lg]: "auto" },
    paddingBlock: "0.625rem",
    paddingInline: "0.875rem",
    position: "relative",
    textAlign: "start",
    whiteSpace: "pre",
    width: "fit-content",
  },
})
