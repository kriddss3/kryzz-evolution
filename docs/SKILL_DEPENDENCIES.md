# Skills core dependency inventory

This source preview adds **24 third-party crate versions on Linux and 30 on Windows**, plus the local `kryzz-skills` crate on each target. The locked dependency trees contain no removals. The two `base64` versions are separate packages.

**Before a binary release, regenerate and review the full notices for each actual shipping target.** This inventory records changes only. It neither replaces nor edits any previous release notices.

## Scope

| Target | Previous packages | Preview packages | Added |
| --- | ---: | ---: | ---: |
| Linux `x86_64-unknown-linux-gnu` | 228 | 253 | 25 |
| Windows `x86_64-pc-windows-gnullvm` | 143 | 174 | 31 |

Counts include the desktop root, the new local crate, normal dependencies, build dependencies and procedural macros. Cargo's resolved tree can include code used only by the compiler. Dev-only dependencies, Python, separately built launcher and installer crates, and unselected targets are outside this comparison. “Existing” means that package version was already present on that target.

## New package versions

The identifiers below come from each package's Cargo metadata. For readability, the legacy `MIT/Apache-2.0` spelling on `fallible-iterator`, `fallible-streaming-iterator` and `vcpkg` is displayed as `MIT OR Apache-2.0`. The local `kryzz-skills` entry records its own declared license. [Cargo license expression reference](https://doc.rust-lang.org/cargo/reference/manifest.html#the-license-and-license-file-fields).

| Package | Version | SPDX expression | Linux | Windows |
| --- | --- | --- | --- | --- |
| `base64` | 0.22.1 | `MIT OR Apache-2.0` | New | New |
| `base64` | 0.23.1 | `MIT OR Apache-2.0` | New | New |
| `bytes` | 1.12.2 | `MIT` | New | New |
| `cc` | 1.16.0 | `MIT OR Apache-2.0` | Existing | New |
| `fallible-iterator` | 0.3.0 | `MIT OR Apache-2.0` | New | New |
| `fallible-streaming-iterator` | 0.1.9 | `MIT OR Apache-2.0` | New | New |
| `find-msvc-tools` | 0.1.18 | `MIT OR Apache-2.0` | Existing | New |
| `getrandom` | 0.2.17 | `MIT OR Apache-2.0` | New | New |
| `hashbrown` | 0.14.5 | `MIT OR Apache-2.0` | New | New |
| `hashlink` | 0.9.1 | `MIT OR Apache-2.0` | New | New |
| `http` | 1.6.0 | `MIT OR Apache-2.0` | New | New |
| `httparse` | 1.10.1 | `MIT OR Apache-2.0` | New | New |
| `kryzz-skills` | 0.1.0 | `Apache-2.0` | New | New |
| `libsqlite3-sys` | 0.30.1 | `MIT` | New | New |
| `pkg-config` | 0.3.34 | `MIT OR Apache-2.0` | Existing | New |
| `ring` | 0.17.14 | `Apache-2.0 AND ISC` | New | New |
| `rusqlite` | 0.32.1 | `MIT` | New | New |
| `rustls` | 0.23.49 | `Apache-2.0 OR ISC OR MIT` | New | New |
| `rustls-pki-types` | 1.16.0 | `MIT OR Apache-2.0` | New | New |
| `rustls-webpki` | 0.103.17 | `ISC` | New | New |
| `serde` | 1.0.230 | `MIT OR Apache-2.0` | Existing | New |
| `serde_derive` | 1.0.230 | `MIT OR Apache-2.0` | Existing | New |
| `shlex` | 2.0.1 | `MIT OR Apache-2.0` | Existing | New |
| `subtle` | 2.6.1 | `BSD-3-Clause` | New | New |
| `untrusted` | 0.9.0 | `ISC` | New | New |
| `ureq` | 3.3.0 | `MIT OR Apache-2.0` | New | New |
| `ureq-proto` | 0.6.5 | `MIT OR Apache-2.0` | New | New |
| `utf8-zero` | 0.8.1 | `MIT OR Apache-2.0` | New | New |
| `vcpkg` | 0.2.15 | `MIT OR Apache-2.0` | New | New |
| `webpki-roots` | 1.0.12 | `CDLA-Permissive-2.0` | New | New |
| `zeroize` | 1.9.2 | `Apache-2.0 OR MIT` | New | New |

## Bundled components and release review

- The preview enables `rusqlite` features `bundled` and `limits`. The MIT-licensed `libsqlite3-sys` 0.30.1 crate includes the SQLite **3.46.0** C amalgamation. SQLite's authors describe its deliverable code as dedicated to the public domain. Keep that attribution separate from the two Rust wrappers' MIT notices. [SQLite copyright and public-domain dedication](https://www.sqlite.org/copyright.html).
- The inspected `libsqlite3-sys-0.30.1/sqlite3/sqlite3.c` has SHA-256 `c01235302fe80da901fb70c7622c39147e29d9f29b7f6eb746b23517f320c90d`. Its `SQLITE_SOURCE_ID` records check-in `96c92aba00c8375bc32fafcdf12429c58bd8aabfcadab6683e35bbb9cdebf19e`.
- Inspect the full `ring` license set, including `LICENSE-BoringSSL`, `LICENSE-other-bits` and the nested `src/polyfill/once_cell` notices. Include the certificate-root dataset's `webpki-roots` license text alongside Rustls and WebPKI notices.
- At packaging time, check actual fonts, Rust standard library, compiler runtime, CPython distribution and separately built Windows tools again. A change of lockfile, compiler, feature set or target can change the inventory.

## Reproduction

In each source tree, run the following for each target above. Deduplicate by package name and version, compare the two resolved sets, then join additions to the matching package metadata.

```text
cargo tree --locked --offline --manifest-path desktop/Cargo.toml --target <target> --edges normal,build --prefix none --format "{p}"
cargo metadata --locked --offline --format-version 1 --manifest-path desktop/Cargo.toml --filter-platform <target>
```

Cargo 1.91.1 was used with these `desktop/Cargo.lock` SHA-256 values.

| Source tree | SHA-256 |
| --- | --- |
| `evolution` | `41f4d5b3b11db848c90e4bfdd931b1aec4e61385eeb85293397363189fb17203` |
| `skills-preview` | `020eff77a376597a7d22a4afd87fb5cada371a551beba6cbd5817b1dbd607631` |

