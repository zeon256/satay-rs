<table>
  <tr>
    <td width="190" align="center">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="website/public/logo-dark.svg">
        <img src="website/public/logo.svg" alt="satay-rs logo" width="160">
      </picture>
    </td>
    <td>
      <h1>Satay</h1>
      <p>
        <a href="https://crates.io/crates/satay-runtime"><img src="https://img.shields.io/crates/d/satay-runtime" alt="Crates.io Downloads"></a>
        <a href="https://docs.rs/satay-codegen"><img src="https://img.shields.io/docsrs/satay-codegen" alt="Docs.rs"></a>
        <a href="#license"><img src="https://img.shields.io/badge/license-Apache--2.0%2FMIT-blue" alt="License"></a>
        <a href="https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/"><img src="https://img.shields.io/badge/MSRV-1.100.0-orange" alt="MSRV"></a>
        <a href="https://doc.rust-lang.org/edition-guide/rust-2024/"><img src="https://img.shields.io/badge/Rust-2024-blue" alt="Rust Edition"></a>
      </p>
      <p>
        satay is a Rust OpenAPI client generator for <a href="https://fasterthanli.me/articles/the-case-for-sans-io">sans-io</a> clients. It generates typed request builders, response decoders, and validation <a href="https://rust-unofficial.github.io/patterns/patterns/behavioural/newtype.html">newtypes</a> from OpenAPI constraints while leaving HTTP, WebSocket, tests, WASM, and other transports under your application's control.
      </p>
      <p>
        Named after <strong>sate</strong> /ˈsɑː.teɪ/, the Malay and Indonesian word for meat threaded on a skewer and grilled.
      </p>
    </td>
  </tr>
</table>

> [!WARNING]
> Satay is work in progress and currently prioritizes generating `lta-rs` clients with good ergonomics and validation. Support for other OpenAPI specs will grow as the supported subset becomes explicit and tested.

## Motivation

I've been bitten by the sans-io bug after I used [rusty-s3](https://github.com/paolobarbolini/rusty-s3) and got so inspired by it that I told myself that all SDK clients that I am gonna make will be sans-io. After maintaining [lta-rs](httpps://github.com/lta-rs/lta-rs) with multiple different implementation for blocking, async, different client backends, sans-io approach is the most reasonable one. This will significantly reduce maintainence time as well as bugs cos we no longer have to depend on those backends! Another reason why I started this project is because there isn't any OpenAPI generator for Rust that generates adequately high quality Rust code that is nice to use from a DX perspective and I want to change that.

## Features

- Generates from OpenAPI 3.1 documents
- Sans-IO design from the ground up, with optional transport adapters for `reqwest` and `ureq`
- Validation newtypes for OpenAPI string, number, integer, and array constraints
- Automatic number type deduction from specified bounds (i.e. if `maximum` is less than `u8::MAX`, the generated type will be a `u8` newtype instead of `u64`)

## Quick Start

Install the CLI from crates.io:

```bash
cargo install satay-cli
satay --help
```

Generate Rust code from an OpenAPI document:

```bash
satay generate rust --input openapi.yaml --output src/generated --rustfmt
```

Or generate TypeScript code (Zod v4 schemas + `better-result` sans-IO client + built-in `fetch` adapter):

```bash
satay generate typescript --input openapi.yaml --output src/generated --oxfmt
```

By default Satay writes `mod.rs` at the root of the output directory. Use `--lib` to emit `lib.rs` instead when generating a standalone crate root.

Use `--split --name <name>` (or `--models-name` / `--client-name`, plus optional `--models-output` / `--client-output` for workspace-root layouts) to generate separate models and client packages, so other crates can depend on the models without the client. See the [`satay-cli` README](crates/satay-cli/README.md) for details.

Then use the generated action API with whichever transport you want. With the `satay-reqwest` adapter, the call site can stay compact:

```rust
include!(concat!(env!("OUT_DIR"), "/satay_generated.rs"));

use generated::{Api, GetBusArrivalResponse};
use satay_reqwest::{ReqwestActionExt, reqwest};
use std::{env, error::Error};

use crate::generated::BusServiceNumber;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let api = Api::new().account_key(env::var("LTA_ACCOUNT_KEY")?);

    let client = reqwest::Client::new();
    let response = api
        .bus()
        .get_arrival(83139)
        .service_no(BusServiceNumber::try_new("15")?)
        .send_with(&client)
        .await?;

    match response {
        GetBusArrivalResponse::Ok(arrival) => {
            println!("{:?}", arrival);
        }
        GetBusArrivalResponse::UnexpectedStatus(status, body) => {
            eprintln!(
                "unexpected status {status}: {}",
                String::from_utf8_lossy(&body)
            );
        }
    }

    Ok(())
}
```

The adapter is optional. Generated actions expose the same IO-free boundary directly:

```rust
let request: http::Request<Vec<u8>> = action.request()?;

// Send `request` with reqwest, ureq, hyper, tests, WASM, WebSocket, or your own transport.

let response = satay_runtime::ResponseParts { status, headers, body };
let decoded = generated::GetBusArrivalAction::<String>::decode(response.as_bytes())?;
```
 
## What It Generates

- Rust structs, flattened `allOf` object structs, supported `anyOf`/`oneOf` unions, supported discriminator unions, string enums, primitive aliases, constrained newtypes from `components.schemas`, and named inline structs for supported nested JSON `allOf` object schemas.
- Operation input builders with required constructor arguments and chainable optional setters.
- Request builders that return `http::Request<Vec<u8>>` without choosing a transport.
- Response decoders for known JSON responses, preserving unknown statuses as `UnexpectedStatus(http::StatusCode, Vec<u8>)`.
- Optional `Api` action builders for base URL, API-key auth, request construction, and response decoding.
- `serde` derives and field renames behind a generated crate `serde` feature.
- `nutype` validation for OpenAPI string, number, integer, and array bounds.
- Satay extensions under `x-satay` for typed string parsing, strict sentinel values, integer primitive overrides, enum variant names, target-neutral property identifiers, lossy optional fields, and ignored wire-only properties.

Generated code that represents OpenAPI validation constraints uses `nutype` newtypes. Add these dependencies to crates that compile constrained generated clients:

```toml
nutype = { version = "0.8", default-features = false, features = ["serde"] }
```

When the OpenAPI spec contains string `pattern` constraints, also enable `regex` on both `nutype` and `satay-runtime` (or `satay-model` in split mode, which handles this automatically):

```toml
nutype = { version = "0.8", default-features = false, features = ["serde", "regex"] }
satay-runtime = { version = "...", features = ["regex"] }
```

OpenAPI `pattern` uses ECMA-262 regex syntax, while Satay validates patterns using Rust's `regex` crate at generation time. Common patterns are usually compatible, while JavaScript-only features such as lookahead, lookbehind, and backreferences are rejected during code generation.

## Docs

- [Supported OpenAPI subset](docs/support.md)
- [Generated validation newtypes](docs/validation.md)
- [Satay extensions](docs/extensions.md)
- [Action builders and transport adapters](docs/transports.md)

## Examples

- [examples/reqwest](examples/reqwest): generates from `examples/openapi.yaml` at build time, sends the request with `reqwest`, and decodes with the generated action API.
- [examples/reqwest-blocking](examples/reqwest-blocking): uses the same generated action API with `reqwest::blocking`.
- [examples/reqwest-manual](examples/reqwest-manual): sends with `reqwest` directly without using `satay-reqwest`.
- [examples/tungstenite-ws](examples/tungstenite-ws): sends generated actions over a local WebSocket using `tokio-tungstenite`.
- [examples/ureq](examples/ureq): sends generated actions with `ureq`.

## Workspace

- [crates/satay-cli](crates/satay-cli): user-facing `satay` executable (`satay generate rust` / `satay generate typescript`).
- [crates/satay-ir](crates/satay-ir): target-neutral semantic IR graph.
- [crates/satay-codegen](crates/satay-codegen): OpenAPI 3.1 parser, normalizer, and Rust codegen facade.
- [crates/satay-codegen-rust](crates/satay-codegen-rust): Rust code-generation backend consuming `satay-ir`.
- [crates/satay-codegen-typescript](crates/satay-codegen-typescript): TypeScript code-generation backend (Zod v4 + `better-result` + OXC) consuming `satay-ir`.
- [crates/satay-oas3](crates/satay-oas3): in-tree `oas3` source fork with its upstream companion crate, integration tests, and fixtures.
- [crates/satay-model](crates/satay-model): model support types and serde helpers for generated crates (re-exported by `satay-runtime`).
- [crates/satay-runtime](crates/satay-runtime): small IO-free support crate for generated clients.
- [crates/satay-storage](crates/satay-storage): independent `no_std` storage families for text, contiguous collections, and maps.
- [crates/satay-reqwest](crates/satay-reqwest): adapter traits for sending generated actions with `reqwest`.
- [crates/satay-ureq](crates/satay-ureq): adapter traits for sending generated actions with `ureq`.

## Security

Please see [SECURITY.md](SECURITY.md) for the security policy, reporting guidelines, and hardening techniques used in this project.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.


## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
