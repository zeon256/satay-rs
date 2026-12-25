//! Inline TypeScript runtime helpers for models (Zod v4 codecs), clients (`better-result`), and Fetch.

use crate::ImportExtension;
use crate::render::relative_specifier;

/// Individual inline Zod v4 codec helpers that may be emitted in `models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum ModelHelper {
    IsRecord = 1 << 0,
    StringToInt = 1 << 1,
    StringToNumber = 1 << 2,
    StringToBool = 1 << 3,
    IntToBool = 1 << 4,
    MappedBool = 1 << 5,
    IsoDate = 1 << 6,
    IsoNaiveDatetime = 1 << 7,
    IsoOffsetDatetime = 1 << 8,
    UnixTimeNumber = 1 << 9,
    UnixTimeString = 1 << 10,
    Range = 1 << 11,
    Coordinates = 1 << 12,
    NoneIf = 1 << 13,
    TreatErrorAsNull = 1 << 14,
    EncodeBranch = 1 << 15,
    WithTag = 1 << 16,
}

/// Bitset of inline Zod v4 codec helpers needed in `models.ts`.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ModelHelperFlags(u32);

impl ModelHelperFlags {
    pub(crate) fn enable(&mut self, helper: ModelHelper) {
        self.0 |= helper as u32;
    }

    fn has(self, helper: ModelHelper) -> bool {
        (self.0 & (helper as u32)) != 0
    }
}

/// Feature flags indicating which optional client runtime helpers/errors are needed.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct ClientRuntimeFeatures {
    pub(crate) has_projections: bool,
    pub(crate) has_request_encoding: bool,
}

/// Renders only the inline Zod v4 codec helpers actually used by `models.ts`.
///
/// Only depends on `zod` — zero `better-result` or HTTP dependencies.
pub(crate) fn render_model_runtime_helpers(flags: ModelHelperFlags) -> String {
    let mut out = String::new();

    if flags.has(ModelHelper::IsRecord) || flags.has(ModelHelper::Coordinates) {
        out.push_str(HELPER_IS_RECORD);
        out.push('\n');
    }
    if flags.has(ModelHelper::StringToInt) || flags.has(ModelHelper::UnixTimeString) {
        out.push_str(HELPER_STRING_TO_INT);
        out.push('\n');
    }
    if flags.has(ModelHelper::StringToNumber) {
        out.push_str(HELPER_STRING_TO_NUMBER);
        out.push('\n');
    }
    if flags.has(ModelHelper::StringToBool) {
        out.push_str(HELPER_STRING_TO_BOOL);
        out.push('\n');
    }
    if flags.has(ModelHelper::IntToBool) {
        out.push_str(HELPER_INT_TO_BOOL);
        out.push('\n');
    }
    if flags.has(ModelHelper::MappedBool) {
        out.push_str(HELPER_MAPPED_BOOL);
        out.push('\n');
    }
    if flags.has(ModelHelper::IsoDate) {
        out.push_str(HELPER_ISO_DATE);
        out.push('\n');
    }
    if flags.has(ModelHelper::IsoNaiveDatetime) {
        out.push_str(HELPER_ISO_NAIVE_DATETIME);
        out.push('\n');
    }
    if flags.has(ModelHelper::IsoOffsetDatetime) {
        out.push_str(HELPER_ISO_OFFSET_DATETIME);
        out.push('\n');
    }
    if flags.has(ModelHelper::UnixTimeNumber) {
        out.push_str(HELPER_UNIX_TIME_NUMBER);
        out.push('\n');
    }
    if flags.has(ModelHelper::UnixTimeString) {
        out.push_str(HELPER_UNIX_TIME_STRING);
        out.push('\n');
    }
    if flags.has(ModelHelper::Range) {
        out.push_str(HELPER_RANGE);
        out.push('\n');
    }
    if flags.has(ModelHelper::Coordinates) {
        out.push_str(HELPER_COORDINATES);
        out.push('\n');
    }
    if flags.has(ModelHelper::NoneIf) {
        out.push_str(HELPER_NONE_IF);
        out.push('\n');
    }
    if flags.has(ModelHelper::TreatErrorAsNull) {
        out.push_str(HELPER_TREAT_ERROR_AS_NULL);
        out.push('\n');
    }
    if flags.has(ModelHelper::EncodeBranch) {
        out.push_str(HELPER_ENCODE_BRANCH);
        out.push('\n');
    }
    if flags.has(ModelHelper::WithTag) {
        out.push_str(HELPER_WITH_TAG);
        out.push('\n');
    }

    out
}

const HELPER_IS_RECORD: &str = r#"const __isRecord = (value: unknown): boolean =>
  typeof value === "object" && value !== null && !Array.isArray(value);
"#;

const HELPER_STRING_TO_INT: &str = r#"const __stringToInt = /*#__PURE__*/ z.codec(z.string(), z.number().int(), {
  decode: (value, ctx) => {
    const trimmed = value.trim();
    if (!/^[+-]?\d+$/.test(trimmed)) {
      ctx.issues.push({
        code: "custom",
        message: `invalid integer string: ${value}`,
        input: value,
      });
      return z.NEVER;
    }
    const parsed = Number(trimmed);
    if (!Number.isSafeInteger(parsed)) {
      ctx.issues.push({
        code: "custom",
        message: `integer out of safe range: ${value}`,
        input: value,
      });
      return z.NEVER;
    }
    return parsed;
  },
  encode: (value) => String(Math.trunc(value)),
});
"#;

const HELPER_STRING_TO_NUMBER: &str = r#"const __stringToNumber = /*#__PURE__*/ z.codec(z.string(), z.number(), {
  decode: (value, ctx) => {
    const trimmed = value.trim();
    if (trimmed.length === 0) {
      ctx.issues.push({
        code: "custom",
        message: "empty number string",
        input: value,
      });
      return z.NEVER;
    }
    const parsed = Number(trimmed);
    if (!Number.isFinite(parsed)) {
      ctx.issues.push({
        code: "custom",
        message: `invalid number string: ${value}`,
        input: value,
      });
      return z.NEVER;
    }
    return parsed;
  },
  encode: String,
});
"#;

const HELPER_STRING_TO_BOOL: &str = r#"const __stringToBool = /*#__PURE__*/ z.codec(z.string(), z.boolean(), {
  decode: (value, ctx) => {
    if (value === "true" || value === "1") {
      return true;
    }
    if (value === "false" || value === "0") {
      return false;
    }
    ctx.issues.push({
      code: "custom",
      message: `invalid boolean string: ${value}`,
      input: value,
    });
    return z.NEVER;
  },
  encode: (value) => (value ? "true" : "false"),
});
"#;

const HELPER_INT_TO_BOOL: &str = r#"const __intToBool = /*#__PURE__*/ z.codec(z.number().int(), z.boolean(), {
  decode: (value, ctx) => {
    if (value === 1) {
      return true;
    }
    if (value === 0) {
      return false;
    }
    ctx.issues.push({
      code: "custom",
      message: `invalid integer boolean: ${value}`,
      input: value,
    });
    return z.NEVER;
  },
  encode: (value) => (value ? 1 : 0),
});
"#;

const HELPER_MAPPED_BOOL: &str = r#"function __mappedBool(
  trueValues: readonly [string, ...Array<string>],
  falseValues: readonly [string, ...Array<string>],
  unknownAs?: boolean,
) {
  return z.codec(z.string(), z.boolean(), {
    decode: (value, ctx) => {
      if (trueValues.includes(value)) {
        return true;
      }
      if (falseValues.includes(value)) {
        return false;
      }
      if (unknownAs !== undefined) {
        return unknownAs;
      }
      ctx.issues.push({
        code: "custom",
        message: `unexpected mapped boolean value: ${value}`,
        input: value,
      });
      return z.NEVER;
    },
    encode: (value) => (value ? trueValues[0] : falseValues[0]),
  });
}
"#;

const HELPER_ISO_DATE: &str = r"const __isoDateToDate = /*#__PURE__*/ z.codec(z.iso.date(), z.date(), {
  decode: (value) => new Date(`${value}T00:00:00.000Z`),
  encode: (value) => value.toISOString().slice(0, 10),
});
";

const HELPER_ISO_NAIVE_DATETIME: &str = r#"const __isoNaiveDatetimeToDate = /*#__PURE__*/ z.codec(
  z.iso.datetime({ local: true }),
  z.date(),
  {
    decode: (value) => new Date(value.endsWith("Z") ? value : `${value}Z`),
    encode: (value) => value.toISOString().replace(/Z$/, ""),
  },
);
"#;

const HELPER_ISO_OFFSET_DATETIME: &str = r"const __isoOffsetDatetimeToDate = /*#__PURE__*/ z.codec(
  z.iso.datetime({ offset: true }),
  z.date(),
  {
    decode: (value) => new Date(value),
    encode: (value) => value.toISOString(),
  },
);
";

const HELPER_UNIX_TIME_NUMBER: &str = r"const __unixTimeNumberToDate = /*#__PURE__*/ z.codec(z.number().int(), z.date(), {
  decode: (value) => new Date(value * 1000),
  encode: (value) => Math.trunc(value.getTime() / 1000),
});
";

const HELPER_UNIX_TIME_STRING: &str = r"const __unixTimeStringToDate = /*#__PURE__*/ z.codec(__stringToInt, z.date(), {
  decode: (value) => new Date(value * 1000),
  encode: (value) => Math.trunc(value.getTime() / 1000),
});
";

const HELPER_RANGE: &str = r#"function __rangeCodec(boundSchema: z.ZodType<number, number>, integer: boolean) {
  const numPat = integer
    ? String.raw`[+-]?\d+`
    : String.raw`[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?`;
  const rangeRe = new RegExp(String.raw`^(${numPat})?\s*-\s*(${numPat})?$`);
  const singleRe = new RegExp(`^${numPat}$`);
  const parseBound = (raw: string | undefined): number | null | undefined => {
    if (raw === undefined || raw.length === 0) {
      return null;
    }
    const num = Number(raw);
    if (integer) {
      return Number.isSafeInteger(num) ? num : undefined;
    }
    return Number.isFinite(num) ? num : undefined;
  };
  return z.codec(
    z.string(),
    z
      .object({
        min: boundSchema.nullable(),
        max: boundSchema.nullable(),
      })
      .refine(({ min, max }) => min === null || max === null || min <= max, {
        message: "range minimum must not exceed maximum",
      }),
    {
      decode: (value, ctx) => {
        const trimmed = value.trim();
        if (trimmed.length === 0) {
          return { min: null, max: null };
        }
        let rawMin: string | undefined;
        let rawMax: string | undefined;
        const rangeMatch = rangeRe.exec(trimmed);
        if (rangeMatch !== null) {
          rawMin = rangeMatch[1];
          rawMax = rangeMatch[2];
        } else if (singleRe.test(trimmed)) {
          rawMin = trimmed;
          rawMax = trimmed;
        } else {
          ctx.issues.push({
            code: "custom",
            message: `invalid range string: ${value}`,
            input: value,
          });
          return z.NEVER;
        }
        const min = parseBound(rawMin);
        const max = parseBound(rawMax);
        if (min === undefined || max === undefined) {
          ctx.issues.push({
            code: "custom",
            message: `invalid range bound: ${value}`,
            input: value,
          });
          return z.NEVER;
        }
        if (min !== null && max !== null && min > max) {
          ctx.issues.push({
            code: "custom",
            message: `range minimum (${min}) exceeds maximum (${max}): ${value}`,
            input: value,
          });
          return z.NEVER;
        }
        return { min, max };
      },
      encode: ({ min, max }) => {
        if (min !== null && max !== null) {
          return `${min}-${max}`;
        }
        if (min !== null) {
          return `${min}-`;
        }
        if (max !== null) {
          return `-${max}`;
        }
        return "";
      },
    },
  );
}
"#;

const HELPER_COORDINATES: &str = r#"function __coordinatesCodec<T extends object>(
  targetSchema: z.ZodType<T, unknown>,
  wireA: string,
  wireB: string,
  domainPair: (value: T) => readonly [unknown, unknown],
  delimiter: string,
) {
  return z.codec(
    z.string(),
    z.custom<T>(__isRecord, { message: "Expected coordinate object" }),
    {
      decode: (value, ctx) => {
        const [rawA, rawB, ...rest] = value.split(delimiter).map((part) => part.trim());
        if (rawA === undefined || rawB === undefined || rest.length > 0) {
          ctx.issues.push({
            code: "custom",
            message: `expected 2 coordinate values separated by '${delimiter}'`,
            input: value,
          });
          return z.NEVER;
        }
        if (rawA.length === 0 || rawB.length === 0) {
          ctx.issues.push({
            code: "custom",
            message: `invalid numeric coordinates: ${value}`,
            input: value,
          });
          return z.NEVER;
        }
        const a = Number(rawA);
        const b = Number(rawB);
        if (!Number.isFinite(a) || !Number.isFinite(b)) {
          ctx.issues.push({
            code: "custom",
            message: `invalid numeric coordinates: ${value}`,
            input: value,
          });
          return z.NEVER;
        }
        const candidate = { [wireA]: a, [wireB]: b };
        const parsed = targetSchema.safeParse(candidate);
        if (!parsed.success) {
          for (const issue of parsed.error.issues) {
            ctx.issues.push({
              code: "custom",
              message: issue.message,
              path: issue.path,
              input: value,
            });
          }
          return z.NEVER;
        }
        return parsed.data;
      },
      encode: (value) => {
        const [a, b] = domainPair(value);
        return `${String(a)}${delimiter}${String(b)}`;
      },
    },
  );
}
"#;

const HELPER_NONE_IF: &str = r#"function __noneIf<T>(
  sentinels: ReadonlyArray<string>,
  inner: z.ZodType<T, string>,
) {
  return z.codec(z.string().nullable(), z.custom<T | null>(), {
    decode: (value, ctx) => {
      if (value === null || sentinels.includes(value)) {
        return null;
      }
      const parsed = inner.safeParse(value);
      if (parsed.success) {
        return parsed.data;
      }
      for (const issue of parsed.error.issues) {
        ctx.issues.push({
          code: "custom",
          message: issue.message,
          path: issue.path,
          input: value,
        });
      }
      return z.NEVER;
    },
    encode: (value, ctx) => {
      if (value === null) {
        return null;
      }
      const encoded = inner.safeEncode(value);
      if (encoded.success) {
        return encoded.data;
      }
      for (const issue of encoded.error.issues) {
        ctx.issues.push({
          code: "custom",
          message: issue.message,
          path: issue.path,
          input: value,
        });
      }
      return z.NEVER;
    },
  });
}
"#;

const HELPER_TREAT_ERROR_AS_NULL: &str = r#"function __treatErrorAsNull<T>(inner: z.ZodType<T, unknown>) {
  return z.codec(z.unknown(), z.custom<T | null>(), {
    decode: (value) => {
      const parsed = inner.safeParse(value);
      return parsed.success ? parsed.data : null;
    },
    encode: (value, ctx) => {
      if (value === null) {
        return null;
      }
      const encoded = inner.safeEncode(value);
      if (encoded.success) {
        return encoded.data;
      }
      for (const issue of encoded.error.issues) {
        ctx.issues.push({
          code: "custom",
          message: issue.message,
          path: issue.path,
          input: value,
        });
      }
      return z.NEVER;
    },
  });
}
"#;

const HELPER_ENCODE_BRANCH: &str = r"const __encodeBranch = (schema: z.ZodType<unknown, unknown>, value: unknown) =>
  schema.safeEncode(value);
";

// Recursive branch schemas are typed `z.ZodType<T, unknown>`, so the encoded
// payload is `unknown` and cannot be spread directly.
const HELPER_WITH_TAG: &str = r#"const __withTag = (data: unknown, key: string, tag: string) =>
  typeof data === "object" && data !== null ? { ...data, [key]: tag } : { [key]: tag };
"#;

/// Renders the inline client `runtime.ts` file (depends on `zod` and `better-result`).
pub(crate) fn render_client_runtime(features: ClientRuntimeFeatures) -> String {
    let mut out = String::new();
    out.push_str(RUNTIME_HEADER);
    if features.has_request_encoding {
        out.push_str(RUNTIME_ENCODE_ERROR);
    }
    out.push_str(RUNTIME_INVALID_JSON_ERROR);
    if features.has_projections {
        out.push_str(RUNTIME_PROJECTION_ERROR);
    }
    out.push_str(RUNTIME_DECODE_ERROR);
    out.push_str(if features.has_request_encoding {
        RUNTIME_REQUEST_ERROR_WITH_ENCODE
    } else {
        RUNTIME_REQUEST_ERROR_BASE
    });
    out.push_str(if features.has_projections {
        RUNTIME_RESPONSE_DECODE_ERROR_WITH_PROJECTION
    } else {
        RUNTIME_RESPONSE_DECODE_ERROR_BASE
    });
    out.push_str(RUNTIME_CORE_HELPERS);
    if features.has_request_encoding {
        out.push_str(RUNTIME_ENCODE_HELPERS);
    }
    out.push_str(RUNTIME_DECODE_HELPERS);
    if features.has_projections {
        out.push_str(RUNTIME_PROJECTION_DECODER);
    }
    out
}

/// Renders the default Web Platform `fetch` transport adapter (`fetch.ts`).
pub(crate) fn render_fetch_adapter(ext: ImportExtension) -> String {
    let runtime = relative_specifier("./runtime", ext);
    format!(
        "import {{ Result, TaggedError }} from \"better-result\";
import {{ setHeader }} from {runtime};
import type {{ Action, RequestError, ResponseDecodeError }} from {runtime};
{FETCH_ADAPTER_BODY}"
    )
}

const RUNTIME_HEADER: &str = r#"import { Result, TaggedError } from "better-result";
import type { z } from "zod";

/** Supported HTTP methods for generated sans-IO requests. */
export type HttpMethod =
  | "GET"
  | "POST"
  | "PUT"
  | "PATCH"
  | "DELETE"
  | "HEAD"
  | "OPTIONS"
  | "TRACE";

/** Transport-agnostic HTTP request produced by an Action. */
export interface RequestParts {
  method: HttpMethod;
  url: string;
  headers: Record<string, string>;
  body?: string;
}

/** Transport-agnostic HTTP response consumed by an Action decoder. */
export interface ResponseParts {
  status: number;
  headers: Record<string, string>;
  body: Uint8Array | string;
}

/** Request URL could not be constructed or failed URL validation. */
export class InvalidUrlError extends TaggedError("InvalidUrlError")<{
  message: string;
  cause?: unknown;
}> {}
"#;

const RUNTIME_ENCODE_ERROR: &str = r#"
/** Request payload or parameter failed schema encoding. */
export class EncodeError extends TaggedError("EncodeError")<{
  message: string;
  issues: Array<z.core.$ZodIssue>;
}> {}
"#;

const RUNTIME_INVALID_JSON_ERROR: &str = r#"
/** Response body was not valid JSON. */
export class InvalidJsonError extends TaggedError("InvalidJsonError")<{
  message: string;
  status: number;
  headers: Record<string, string>;
  body: string;
  cause?: unknown;
}> {}
"#;

const RUNTIME_PROJECTION_ERROR: &str = r#"
/** Response envelope did not match the declared response projection. */
export class ProjectionError extends TaggedError("ProjectionError")<{
  message: string;
  status: number;
  headers: Record<string, string>;
  raw: unknown;
}> {}
"#;

const RUNTIME_DECODE_ERROR: &str = r#"
/** Response payload failed Zod schema validation. */
export class DecodeError extends TaggedError("DecodeError")<{
  message: string;
  status: number;
  headers: Record<string, string>;
  raw: unknown;
  issues: Array<z.core.$ZodIssue>;
}> {}
"#;

const RUNTIME_REQUEST_ERROR_WITH_ENCODE: &str = r"
/** Errors that can occur while building a request. */
export type RequestError = InvalidUrlError | EncodeError;
";

const RUNTIME_REQUEST_ERROR_BASE: &str = r"
/** Errors that can occur while building a request. */
export type RequestError = InvalidUrlError;
";

const RUNTIME_RESPONSE_DECODE_ERROR_WITH_PROJECTION: &str = r"
/** Errors that can occur while decoding a response. */
export type ResponseDecodeError = InvalidJsonError | ProjectionError | DecodeError;
";

const RUNTIME_RESPONSE_DECODE_ERROR_BASE: &str = r"
/** Errors that can occur while decoding a response. */
export type ResponseDecodeError = InvalidJsonError | DecodeError;
";

const RUNTIME_CORE_HELPERS: &str = r#"
/** Sans-IO HTTP action pairing request construction with response decoding. */
export interface Action<TResponse> {
  request(): Result<RequestParts, RequestError>;
  decode(response: ResponseParts): Result<TResponse, ResponseDecodeError>;
}

/** Extracts the response union type from an Action. */
export type ActionResponse<A> = A extends Action<infer R> ? R : never;

/** Extracts the 2xx body type(s) from an Action whose responses have `ok: true`. */
export type ActionOkBody<A> =
  Extract<ActionResponse<A>, { ok: true; body: unknown }> extends { body: infer B }
    ? B
    : never;

/** Sets a header case-insensitively, replacing any existing entry with the same lowercase name. */
export function setHeader(
  headers: Record<string, string>,
  name: string,
  value: string,
): void {
  const lower = name.toLowerCase();
  for (const existing of Object.keys(headers)) {
    if (existing.toLowerCase() === lower) {
      delete headers[existing];
    }
  }
  headers[name] = value;
}

/** Encodes a single path segment using RFC 3986 unreserved characters. */
export function encodePathSegment(value: string): string {
  return encodeURIComponent(value).replaceAll(
    /[!'()*]/g,
    (ch) => `%${ch.charCodeAt(0).toString(16).toUpperCase()}`,
  );
}

/** Formats a query parameter key-value pair. */
export function appendQueryPair(
  pairs: Array<string>,
  key: string,
  value: string,
): void {
  pairs.push(`${encodePathSegment(key)}=${encodePathSegment(value)}`);
}

/** Joins a base URL, path, and optional encoded query pairs, validating absolute URLs. */
export function buildUrl(
  baseUrl: string,
  path: string,
  queryPairs: ReadonlyArray<string>,
): Result<string, InvalidUrlError> {
  const trimmedBase = baseUrl.replace(/\/+$/, "");
  const normalizedPath = path.startsWith("/") ? path : `/${path}`;
  const query = queryPairs.length > 0 ? `?${queryPairs.join("&")}` : "";
  const url = `${trimmedBase}${normalizedPath}${query}`;
  if (!url.startsWith("/")) {
    try {
      new URL(url);
    } catch (error) {
      return Result.err(
        new InvalidUrlError({
          message: `invalid request URL: ${url}`,
          cause: error,
        }),
      );
    }
  }
  return Result.ok(url);
}
"#;

const RUNTIME_ENCODE_HELPERS: &str = r"
/** Encodes a schema-backed parameter value into its wire string representation. */
export function encodeParamValue<T>(
  schema: z.ZodType<T, unknown>,
  value: T,
): Result<string, EncodeError> {
  const encoded = schema.safeEncode(value);
  if (!encoded.success) {
    return Result.err(
      new EncodeError({
        message: encoded.error.message,
        issues: encoded.error.issues,
      }),
    );
  }
  return Result.ok(String(encoded.data));
}

/** Encodes a JSON request body via a Zod v4 codec/schema. */
export function encodeJsonBody<T>(
  schema: z.ZodType<T, unknown>,
  value: T,
): Result<string, EncodeError> {
  const encoded = schema.safeEncode(value);
  if (!encoded.success) {
    return Result.err(
      new EncodeError({
        message: encoded.error.message,
        issues: encoded.error.issues,
      }),
    );
  }
  return Result.ok(JSON.stringify(encoded.data));
}
";

const RUNTIME_DECODE_HELPERS: &str = r#"
/** Converts a ResponseParts body to raw bytes. */
export function responseBodyBytes(body: Uint8Array | string): Uint8Array {
  return typeof body === "string" ? new TextEncoder().encode(body) : body;
}

/** Parses a JSON response body and decodes it through a Zod v4 schema/codec. */
export function decodeJsonBody<T>(
  response: ResponseParts,
  schema: z.ZodType<T, unknown>,
): Result<T, InvalidJsonError | DecodeError> {
  const text =
    typeof response.body === "string"
      ? response.body
      : new TextDecoder().decode(response.body);
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (error) {
    return Result.err(
      new InvalidJsonError({
        message: error instanceof Error ? error.message : "invalid JSON response body",
        status: response.status,
        headers: response.headers,
        body: text,
        cause: error,
      }),
    );
  }
  const decoded = schema.safeParse(raw);
  if (!decoded.success) {
    return Result.err(
      new DecodeError({
        message: decoded.error.message,
        status: response.status,
        headers: response.headers,
        raw,
        issues: decoded.error.issues,
      }),
    );
  }
  return Result.ok(decoded.data);
}
"#;

const RUNTIME_PROJECTION_DECODER: &str = r#"
/** Returns whether a parsed JSON value is an object (not `null` or an array). */
function isJsonObject(value: unknown): value is object {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Returns the descriptor of an own property of a parsed JSON object; `undefined` when it is absent or `value` is not an object. */
function ownJsonField(value: unknown, key: string): PropertyDescriptor | undefined {
  return isJsonObject(value) ? Object.getOwnPropertyDescriptor(value, key) : undefined;
}

/** Projects a JSON response envelope (`x-satay.output`) before Zod decoding. */
export function decodeProjectedJsonBody<T>(
  response: ResponseParts,
  schema: z.ZodType<T, unknown>,
  unwrapField: string,
  unwrapRequired: boolean,
  mapField?: string,
  mapRequired?: boolean,
): Result<T, InvalidJsonError | ProjectionError | DecodeError> {
  const text =
    typeof response.body === "string"
      ? response.body
      : new TextDecoder().decode(response.body);
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch (error) {
    return Result.err(
      new InvalidJsonError({
        message: error instanceof Error ? error.message : "invalid JSON response body",
        status: response.status,
        headers: response.headers,
        body: text,
        cause: error,
      }),
    );
  }
  if (!isJsonObject(raw)) {
    return Result.err(
      new ProjectionError({
        message: `expected JSON object envelope to unwrap field '${unwrapField}'`,
        status: response.status,
        headers: response.headers,
        raw,
      }),
    );
  }
  const unwrapped = ownJsonField(raw, unwrapField);
  if (unwrapped === undefined && unwrapRequired) {
    return Result.err(
      new ProjectionError({
        message: `missing required response envelope field '${unwrapField}'`,
        status: response.status,
        headers: response.headers,
        raw,
      }),
    );
  }
  let projected: unknown = unwrapped === undefined ? null : unwrapped.value;

  if (mapField !== undefined && projected !== null) {
    if (!Array.isArray(projected)) {
      return Result.err(
        new ProjectionError({
          message: `expected array at '${unwrapField}' to map field '${mapField}'`,
          status: response.status,
          headers: response.headers,
          raw,
        }),
      );
    }
    const items: ReadonlyArray<unknown> = projected;
    const mapped: Array<unknown> = [];
    for (const item of items) {
      if (!isJsonObject(item)) {
        return Result.err(
          new ProjectionError({
            message: `expected object array item to map field '${mapField}'`,
            status: response.status,
            headers: response.headers,
            raw,
          }),
        );
      }
      const field = ownJsonField(item, mapField);
      if (field !== undefined) {
        const fieldValue: unknown = field.value;
        mapped.push(fieldValue);
      } else if (mapRequired) {
        return Result.err(
          new ProjectionError({
            message: `missing required mapped field '${mapField}'`,
            status: response.status,
            headers: response.headers,
            raw,
          }),
        );
      } else {
        mapped.push(null);
      }
    }
    projected = mapped;
  }

  const decoded = schema.safeParse(projected);
  if (!decoded.success) {
    return Result.err(
      new DecodeError({
        message: decoded.error.message,
        status: response.status,
        headers: response.headers,
        raw: projected,
        issues: decoded.error.issues,
      }),
    );
  }
  return Result.ok(decoded.data);
}
"#;

const FETCH_ADAPTER_BODY: &str = r#"
/** Minimal Fetch API signature accepted by {@link send}. */
export type FetchLike = (
  input: string | URL | Request,
  init?: RequestInit,
) => Promise<Response>;

/** Options for sending a sans-IO Action with the default Fetch adapter. */
export interface SendOptions {
  /** Custom fetch implementation (defaults to `globalThis.fetch`). */
  fetch?: FetchLike;
  /** Optional AbortSignal for request cancellation or timeouts. */
  signal?: AbortSignal;
  /** Extra headers merged case-insensitively on top of action headers. */
  headers?: Record<string, string>;
}

/** Network or transport-level failure returned by {@link send}. */
export class TransportError extends TaggedError("TransportError")<{
  message: string;
  cause?: unknown;
}> {}

/** All errors that can occur while sending a sans-IO Action with {@link send}. */
export type SendError = RequestError | TransportError | ResponseDecodeError;

/** Executes a sans-IO Action using the Web Platform Fetch API. */
export async function send<TResponse>(
  action: Action<TResponse>,
  options: SendOptions = {},
): Promise<Result<TResponse, SendError>> {
  const reqResult = action.request();
  if (reqResult.isErr()) {
    return reqResult;
  }

  const { method, url, headers: actionHeaders, body } = reqResult.value;
  const headers = { ...actionHeaders };
  if (options.headers !== undefined) {
    for (const [key, value] of Object.entries(options.headers)) {
      setHeader(headers, key, value);
    }
  }

  const init: RequestInit = { method, headers };
  if (body !== undefined) {
    init.body = body;
  }
  if (options.signal !== undefined) {
    init.signal = options.signal;
  }

  let response: Response;
  try {
    response = await (options.fetch
      ? options.fetch(url, init)
      : globalThis.fetch(url, init));
  } catch (error) {
    return Result.err(
      new TransportError({
        message: error instanceof Error ? error.message : "network request failed",
        cause: error,
      }),
    );
  }

  const responseHeaders: Record<string, string> = {};
  response.headers.forEach((value, key) => {
    responseHeaders[key] = value;
  });

  let responseBody: Uint8Array;
  try {
    responseBody = new Uint8Array(await response.arrayBuffer());
  } catch (error) {
    return Result.err(
      new TransportError({
        message: error instanceof Error ? error.message : "failed to read response body",
        cause: error,
      }),
    );
  }

  return action.decode({
    status: response.status,
    headers: responseHeaders,
    body: responseBody,
  });
}

/** Creates a reusable sender bound to default Fetch options (custom fetch, headers, signal). */
export function createSender(defaults: SendOptions = {}) {
  return <TResponse>(
    action: Action<TResponse>,
    overrides: SendOptions = {},
  ): Promise<Result<TResponse, SendError>> => {
    const merged: SendOptions = {};
    const fetchFn = overrides.fetch ?? defaults.fetch;
    if (fetchFn !== undefined) {
      merged.fetch = fetchFn;
    }
    const signal = overrides.signal ?? defaults.signal;
    if (signal !== undefined) {
      merged.signal = signal;
    }
    if (defaults.headers !== undefined || overrides.headers !== undefined) {
      const headers = { ...defaults.headers };
      if (overrides.headers !== undefined) {
        for (const [key, value] of Object.entries(overrides.headers)) {
          setHeader(headers, key, value);
        }
      }
      merged.headers = headers;
    }
    return send(action, merged);
  };
}
"#;
