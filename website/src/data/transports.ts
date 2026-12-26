import type { PerLanguage } from "../lib/languages"
import { REPO } from "../lib/site"
import customFetch from "../snippets/custom-fetch.ts?raw"
import fetchClient from "../snippets/fetch.ts?raw"
import noAdapterRust from "../snippets/no-adapter.rs?raw"
import noAdapterTypeScript from "../snippets/no-adapter.ts?raw"
import reqwestBlocking from "../snippets/reqwest-blocking.rs?raw"
import reqwest from "../snippets/reqwest.rs?raw"
import ureq from "../snippets/ureq.rs?raw"
import websocketRust from "../snippets/websocket.rs?raw"
import websocketTypeScript from "../snippets/websocket.ts?raw"

export interface Transport {
  id: string
  label: string
  detail: string
  /** A whole program. */
  code: string
  /** What else a reader needs before the program runs. */
  note?: string
  /** Where to find it. */
  link?: { label: string; href: string }
}

/** Every other transport is compared with `base`. The first one shows first. */
export const transports: PerLanguage<{
  base: Transport
  others: ReadonlyArray<Transport>
}> = {
  rust: {
    base: { id: "reqwest", label: "reqwest", detail: "async", code: reqwest },
    others: [
      {
        id: "reqwest-blocking",
        label: "reqwest",
        detail: "blocking",
        code: reqwestBlocking,
        note: "The blocking client needs satay-reqwest’s “blocking” feature.",
      },
      { id: "ureq", label: "ureq", detail: "blocking", code: ureq },
      {
        id: "rust-no-adapter",
        label: "No adapter",
        detail: "async",
        code: noAdapterRust,
      },
      {
        id: "rust-websocket",
        label: "WebSocket",
        detail: "async",
        code: websocketRust,
        note: "You write the transport, wire and error modules yourself.",
        link: {
          label: "Copy them from the example",
          href: `${REPO}/tree/main/examples/tungstenite-ws/src`,
        },
      },
    ],
  },
  typescript: {
    base: {
      id: "fetch",
      label: "fetch",
      detail: "built in",
      code: fetchClient,
    },
    others: [
      {
        id: "custom-fetch",
        label: "Your own fetch",
        detail: "retries",
        code: customFetch,
      },
      {
        id: "typescript-no-adapter",
        label: "No adapter",
        detail: "by hand",
        code: noAdapterTypeScript,
      },
      {
        id: "typescript-websocket",
        label: "WebSocket",
        detail: "no HTTP",
        code: websocketTypeScript,
        note: "Your server answers with the status, headers and body as JSON.",
      },
    ],
  },
}

/** What each hero option drops into the empty slot. */
export const slots = [
  { id: "reqwest", label: "reqwest" },
  { id: "ureq", label: "ureq" },
  { id: "fetch", label: "fetch" },
  { id: "websocket", label: "WebSocket" },
  { id: "test", label: "a unit test" },
]
