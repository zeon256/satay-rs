# satay-codegen-typescript

TypeScript code-generation backend for Satay.

Consumes a finalized `satay-ir` semantic graph and generates:

- **Zod v4 models** (`models.ts` / split `index.ts`) with auto-`camelCase` fields, bidirectional `z.codec` support for `x-satay` extensions, open string enums (`"a" | "b" | (string & {})`), flat discriminated unions, and recursive schemas.
- **Sans-IO TypeScript client** powered by `better-result` (`Result` + `TaggedError`), emitting `RequestParts`, `ResponseParts`, `Action<TResponse>`, dual-discriminant responses (`ok` + `status`), tag groups, and an inline `runtime.ts` with zero `@satay/*` npm dependencies.
- **Split mode** (`generate_split`) so models (depending only on `zod`) and client (depending on `zod`, `better-result`, and models) can live in separate directories or packages.

## Authentication

Each supported security scheme becomes an optional `ApiOptions` field and a `with<Name>` setter on `Api`:

- `apiKey` in `header` or `query`: the raw value in the named header or query pair.
- `apiKey` in `cookie`: the raw value as `name=<value>`; all cookie credentials are joined into one `Cookie` header. Browsers drop script-set `Cookie` headers, so in a browser rely on the browser's cookie store (`credentials: "include"` on a custom `fetch`) instead. A `Cookie` header passed to `send` replaces the generated one.
- `http` with `scheme: bearer`, `oauth2`, and `openIdConnect`: the raw token as `Authorization: Bearer <token>`. The client does not run OAuth 2.0 or OpenID Connect flows; supply an access token obtained elsewhere.

Every set credential is attached to every request, regardless of each operation's `security`. When several set credentials write the same header (for example an `http` bearer and an `oauth2` scheme), the later-declared one wins; the joined `Cookie` header is written after all other credential headers.

Generation fails when no alternative of an operation's effective `security` can be satisfied, instead of emitting a client whose requests go out unauthenticated. An alternative is unsatisfiable when it requires a scheme the client cannot send (`http` schemes other than bearer, `mutualTLS`, or an undeclared name) or requires two schemes that write the same header or cookie. Unreferenced schemes, anonymous (`{}`) alternatives, and operations with `security: []` are accepted.

Generated output is parsed and printed through OXC (`oxc_parser` + `oxc_codegen`).

## Lint and type-check guarantees

The generated code passes [`@cloudflare/oxlint-config`](https://www.npmjs.com/package/@cloudflare/oxlint-config) (tested with 0.3.0), including its type-aware rules, with no rule overrides, and type-checks under `strict` with `exactOptionalPropertyTypes`, `noUncheckedIndexedAccess`, `noPropertyAccessFromIndexSignature`, and `noUnused*`. Projects can lint the generated directory instead of ignoring it. CI enforces both on every workspace fixture; run the same check locally with `pnpm install && pnpm run check` in `tests/typescript`.

The generated code uses ES2021 APIs (`String.prototype.replaceAll`), so the consuming project's `lib` must include `ES2021` or later, and it requires `zod` 4.1.1 or later. Free-form dictionaries (`additionalProperties: true` or `additionalProperties: {}`) are typed `Record<string, z.core.util.JSONType>` and validated with `z.json()`, so their values must be JSON-serializable when encoded; a bare `{}` schema stays `unknown`.

`format: uri` strings stay typed `string` but are validated with `z.url()` when decoded and encoded, including parameters. Surrounding whitespace is trimmed, but unlike the Rust backend's `Url` the value is not canonicalized: `https://a.test` does not become `https://a.test/`. `pattern`, `minLength`, and `maxLength` still apply to these strings, whereas the Rust backend rejects them.
