# satay-codegen-typescript

TypeScript code-generation backend for Satay.

Consumes a finalized `satay-ir` semantic graph and generates:

- **Zod v4 models** (`models.ts` / split `index.ts`) with auto-`camelCase` fields, bidirectional `z.codec` support for `x-satay` extensions, open string enums (`"a" | "b" | (string & {})`), flat discriminated unions, and recursive schemas.
- **Sans-IO TypeScript client** powered by `better-result` (`Result` + `TaggedError`), emitting `RequestParts`, `ResponseParts`, `Action<TResponse>`, dual-discriminant responses (`ok` + `status`), tag groups, and an inline `runtime.ts` with zero `@satay/*` npm dependencies.
- **Split mode** (`generate_split`) so models (depending only on `zod`) and client (depending on `zod`, `better-result`, and models) can live in separate directories or packages.

Generated output is parsed and printed through OXC (`oxc_parser` + `oxc_codegen`).
