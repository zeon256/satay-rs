import * as stylex from "@stylexjs/stylex"

export const start = stylex.create({
  commands: { width: "100%" },
  next: { display: "flex", flexWrap: "wrap", gap: "0.25rem 1.25rem" },
})
