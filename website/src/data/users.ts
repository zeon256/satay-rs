export interface SatayUser {
  name: string
  description: string
  href: string
  /** Image on a transparent background in public/users/. Shown dithered. */
  logo?: string
  crates?: string
  docs?: string
}

export const USERS_FILE = "website/src/data/users.ts"

export const users: ReadonlyArray<SatayUser> = [
  {
    name: "nea-rs",
    description:
      "Weather and environment data from Singapore’s National Environment Agency.",
    href: "https://github.com/InfiniteUnion/nea-rs",
    logo: "/users/nea-rs.webp",
    crates: "https://crates.io/crates/nea-rs",
    docs: "https://docs.rs/nea-rs",
  },
  {
    name: "lta-rs",
    description: "Buses, trains and traffic from Singapore’s LTA DataMall.",
    href: "https://github.com/InfiniteUnion/lta-rs/tree/lta-next",
    logo: "/users/lta-rs.webp",
  },
]
