export const REPO = "https://github.com/zeon256/satay-rs"
/** Every satay-cli release with its binaries. The newest release may be another crate's. */
export const RELEASES = `${REPO}/releases?q=satay-cli&expanded=true`
export const CRATES = "https://crates.io/crates/satay-cli"
export const INSTALL = "cargo install satay-cli"

export const repoFile = (path: string) => `${REPO}/blob/main/${path}`

export const navigation = [
  { label: "How it works", href: "/#how-it-works" },
  { label: "Types", href: "/#types" },
  { label: "Transports", href: "/#transports" },
  { label: "Tests", href: "/#tests" },
  { label: "Get started", href: "/#start" },
  { label: "Manifesto", href: "/manifesto/" },
]
