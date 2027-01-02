# SigmaOS-apt-cdrom

APT CD-ROM source manager: probe .disk/info discs, emit sources.list lines, list suites (apt-cdrom-inspired).

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `apt-cdrom`, `sigmaos-apt-cdrom`
- **Depends on:** none declared
- **Test evidence:** `Compiles and passes AAA unit tests; tests/build-deb.sh PASS`
- **Next milestone:** Hardware and runtime integration

## Overview

`apt-cdrom`-compatible optical-media identification for SigmaOS — probes a disc/filesystem for a Debian archive layout and emits the matching `deb [ ... ]` sources line.

- **Category:** Package Management
- **Engine:** package_manager
- **Language:** Rust

## Usage

```sh
apt-cdrom probe <path> [suite] [components...]   # identify a disc, print sources line
apt-cdrom suites <path>                          # list suites under dists/
```

Recognizes `.disk/` metadata and `dists/` suite trees; `probe` prints a ready-to-use sources entry for the detected suite/components.

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

Tests follow AAA pattern; where the component mirrors a standard Debian
tool, output is verified byte-identical against the reference
implementation.

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-apt-cdrom_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian
overlay (`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/sigmaos-apt-cdrom` — deliberately **not** the
upstream archive name — so it cannot collide with the corresponding
Debian package. `tests/build-deb.sh` verifies the package. Flags:
`--debug`, `--output=DIR`, `--version=VER` (default `0.1.0-1` from
`Cargo.toml`).

## Debian-track readiness

Ships as `sigmaos-apt-cdrom` in the `trixie-sigmaos` apt overlay — open
release gates (signed publish, HTTPS hosting, installed-system
verification) are tracked in `STATUS.md` "Debian-track readiness".

## What's next

- Declared next milestone: Hardware and runtime integration
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-pkgs-deb](https://github.com/AaryanSinghChauhan09/SigmaOS-pkgs-deb) — overlay publish pipeline
- [SigmaOS-apt](https://github.com/AaryanSinghChauhan09/SigmaOS-apt) — apt front-end
- [SigmaOS-dpkg](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg) — dpkg core

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-apt-cdrom)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
