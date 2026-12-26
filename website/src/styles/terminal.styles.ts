import * as stylex from "@stylexjs/stylex"
import { at } from "./tokens.stylex"

// `data-run` is set by script. Without it, everything shows from the start.
const RUN = ":is([data-run] *)"
const WAITING = ':is([data-run="waiting"] *)'

const appear = stylex.keyframes({ from: { opacity: 0 } })
const type = stylex.keyframes({
  from: { clipPath: "inset(0 100% 0 0)" },
  to: { clipPath: "inset(0)" },
})
const advance = stylex.keyframes({ from: { insetInlineStart: 0 } })
const show = stylex.keyframes({ from: { opacity: 1 }, to: { opacity: 1 } })

/** For the HTML from src/lib/terminal.ts, which sets the custom properties. */
export const terminal = stylex.create({
  // Shows all at once, `--at` into the run.
  output: {
    animationDelay: "var(--at)",
    animationFillMode: "backwards",
    animationName: {
      default: "none",
      [RUN]: { default: appear, [at.still]: "none" },
    },
    animationPlayState: { default: "running", [WAITING]: "paused" },
  },
  // As wide as the command, so the cursor can cross it.
  prompt: {
    display: "inline-block",
    position: "relative",
    textIndent: 0,
    "::after": {
      animationDelay: "var(--at)",
      animationDuration: "var(--typing), var(--busy)",
      animationFillMode: "backwards",
      animationName: {
        default: "none",
        [RUN]: { default: `${advance}, ${show}`, [at.still]: "none" },
      },
      animationPlayState: { default: "running", [WAITING]: "paused" },
      animationTimingFunction: "steps(var(--keys))",
      backgroundColor: "currentColor",
      content: "''",
      insetBlock: "0.3em",
      insetInlineStart: "100%",
      opacity: 0,
      position: "absolute",
      width: "1ch",
    },
  },
  command: {
    animationDelay: "var(--at)",
    animationDuration: "var(--typing)",
    animationFillMode: "backwards",
    animationName: {
      default: "none",
      [RUN]: { default: type, [at.still]: "none" },
    },
    animationPlayState: { default: "running", [WAITING]: "paused" },
    animationTimingFunction: "steps(var(--keys))",
    display: "inline-block",
  },
})
