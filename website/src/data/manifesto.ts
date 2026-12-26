import type { FigureName } from "../lib/figures"
import type { PerLanguage } from "../lib/languages"

export interface Tenet {
  title: string
  figure: FigureName
  body: ReadonlyArray<string>
  code?: PerLanguage<{ code: string; name: string }>
}

export const tenets: ReadonlyArray<Tenet> = [
  {
    title: "A client is two functions",
    figure: "pair",
    body: [
      "One turns your arguments into a request. The other turns a reply into a type. What happens between them is a different job, and good libraries for it already exist.",
    ],
    code: {
      rust: {
        name: "satay_runtime::Action",
        code: `fn request(self) -> Result<http::Request<Self::RequestBody>, Error>;
fn decode(response: ResponseParts<&[u8]>) -> Result<Self::Response<'_>, Error>;`,
      },
      typescript: {
        name: "runtime.ts",
        code: `request(): Result<RequestParts, RequestError>;
decode(response: ResponseParts): Result<TResponse, ResponseDecodeError>;`,
      },
    },
  },
  {
    title: "The transport belongs to the application",
    figure: "slot",
    body: [
      "Your application already has a connection pool, a proxy, timeouts, tracing and opinions about TLS. A library that opens its own sockets ignores all of them.",
      "Satay’s adapters for reqwest and ureq are small, optional crates. Remove them and the client still works.",
    ],
  },
  {
    title: "What the spec knows, the types know",
    figure: "limit",
    body: [
      "If the spec says a bus service number has at most five characters, the sixth one is an error before a request exists. Rust gets a newtype, TypeScript gets a Zod schema, and both check in each direction.",
    ],
  },
  {
    title: "Refuse out loud",
    figure: "stop",
    body: [
      "When Satay meets something it can’t represent, generation fails and tells you where. It doesn’t drop the field, guess a type or leave a comment in the output.",
      "You can leave an operation out, but you have to say so in the spec.",
    ],
  },
  {
    title: "Unknown is a value",
    figure: "unknown",
    body: [
      "APIs grow status codes and enum members without telling anyone. An unexpected status reaches you with its code and its body. An open enum keeps the string it didn’t recognize. Neither one panics.",
    ],
  },
  {
    title: "Generated code gets read",
    figure: "listing",
    body: [
      "Someone will step into it with a debugger or review it in a pull request. So it’s formatted, and it carries the spec’s own descriptions as doc comments. The TypeScript passes a strict, type-aware lint preset with no rules turned off.",
    ],
  },
  {
    title: "The generator follows the same rules",
    figure: "nested",
    body: [
      "Satay’s codegen takes a string and returns files as values. The CLI is the only part that touches a disk. A new target language is a function from the same graph.",
    ],
  },
]

export const reading = [
  {
    title: "The case for sans-io",
    by: "Amos Wenger",
    href: "https://fasterthanli.me/articles/the-case-for-sans-io",
  },
  {
    title: "Network protocols, sans I/O",
    by: "The Python sans-I/O project",
    href: "https://sans-io.readthedocs.io/",
  },
  {
    title: "rusty-s3",
    by: "The crate that started this",
    href: "https://github.com/paolobarbolini/rusty-s3",
  },
]
