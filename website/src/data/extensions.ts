import type { PerLanguage } from "../lib/languages"

export interface ExtensionExample {
  problem: string
  /** What the API sends. */
  wire: string
  /** What you add under `x-satay`. */
  hint: string
  typed: PerLanguage<string>
}

export const extensions: ReadonlyArray<ExtensionExample> = [
  {
    problem: "A number in quotes",
    wire: '"BusStopCode": "83139"',
    hint: "parse-as: u32",
    typed: {
      rust: "bus_stop_code: 83139",
      typescript: "busStopCode: 83139",
    },
  },
  {
    problem: "A string that means “no data”",
    wire: '"Temperature": "NA"',
    hint: "parse-as: f64\nnone-if: [NA]",
    typed: { rust: "temperature: None", typescript: "temperature: null" },
  },
  {
    problem: "An envelope around the answer",
    wire: '{ "value": [ … ] }',
    hint: "output:\n  unwrap-field: value",
    typed: { rust: "Vec<BusService>", typescript: "Array<BusService>" },
  },
]
