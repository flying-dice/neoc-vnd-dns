# neoc-vnd-dns

`dns` is a native [NeoC](https://github.com/flying-dice/neoc) module: a small DNS server for the names a script owns. It
answers `A` and `AAAA` from a table of records the script replaces as a whole, `NXDOMAIN` for every other name, with a
TTL of 30 seconds. It has no dependencies beyond the NeoC module kit: the wire format is under 100 lines (`src/wire.rs`).

```luau
local dns = require("@dns")

assert(dns.serve({ address = "127.0.0.1", port = 18841 }))   -- UDP; a second call for the same address does nothing
assert(dns.set_records({
    { name = "app.home.arpa", address = "10.0.0.2", subdomains = true },   -- also *.app.home.arpa
    { name = "v6.home.arpa", address = "fd00::1" },
}))
```

## The API

Declarations: [`types/dns.d.luau`](types/dns.d.luau), generated from the Rust signatures.

- `dns.serve({ address, port })` listens on UDP and returns the port served (`port = 0` asks for a free one). Servers
  and records are **the process's**: a server runs on a thread of its own for the life of the process, and serving an
  address already served succeeds and changes nothing, so every script of a process may ask for the same server. A
  refused bind is the typed error `bind`.
- `dns.set_records(records)` replaces every record at once. A record is `{ name, address, subdomains? }`: the address's
  family says `A` or `AAAA`; names are case-insensitive and a trailing dot is ignored. An address that is not an IP is
  `bad_address`. A name that matches but has no record of the type asked for answers with no records, not `NXDOMAIN`.

- `dns.set_zone(zone)` does the same from one string with a record per line, `name address` or `name address
  subdomains`, blank lines skipped. It is the cheap way to replace many records: a string crosses into Rust in one copy,
  where a list of tables costs a copy per field (on 200 records, about a tenth of the time of `set_records`). A line
  of another shape is `bad_line`; an address that is not an IP is `bad_address`.

## What the grant means

A native library has the process's full power. A script that holds `dns` can listen on any UDP port the user may bind
and answer any name. Give the grant only to the apps that need it, and trust where the file came from (the `.sha256`
checks the archive against its download, not its publisher).

## Get the library

## Get the library

Each release has one archive per machine, with a `.sha256` next to it. Download it once per machine, into a `native/`
folder in your project:

| machine | `t` | `e` |
|---|---|---|
| Linux x86-64 | `x86_64-unknown-linux-gnu` | `so` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `so` |
| macOS arm64 | `aarch64-apple-darwin` | `dylib` |
| macOS x86-64 | `x86_64-apple-darwin` | `dylib` |

```sh
v=0.1.0 t=x86_64-unknown-linux-gnu e=so   # your machine's row
a=neoc-dns-$v-$t.tar.gz
u=https://github.com/flying-dice/neoc-vnd-dns/releases/download/v$v
curl -fsSLO "$u/$a" && curl -fsSLO "$u/$a.sha256" && shasum -a 256 -c "$a.sha256" &&
  mkdir -p native && tar xzf "$a" -C native "neoc-dns.$e" "types/dns.d.luau" &&
  mv "native/neoc-dns.$e" "native/dns.$e" && rm "$a" "$a.sha256"
```

Nothing is unpacked unless both downloads succeed and `shasum` prints `OK`. Alias the library in your project's
`.luaurc` (`{ "aliases": { "dns": "./native/dns" } }`), require it as `require("@dns")`, and grant it by its
library name, in the project's `neoc.json` (`{ "allow": ["dns"] }`) or on the command line:
`neoc run --allow dns main.luau`. The older bare-name lookup (`require("dns")` with `LUA_CPATH`) still works in
v0.3.2 but is deprecated and retired after it. Don't commit `native/`. Native modules aren't supported on Windows.
[NeoC's native-modules guide for v0.3.3](https://github.com/flying-dice/neoc/blob/v0.3.3/_docs/native-modules/neoc.md)
has the rest.

**What the grant means.** A native library has the process's full power: a script that holds `dns` can do anything
the process can. Say in your README what the module does with that, give the grant only to the apps that need it, and
trust where the file came from (the `.sha256` checks the archive against its download, not its publisher).

The archive's declarations, now at `native/types/dns.d.luau`, declare `require("dns")` only, so luau-lsp rejects
`require("@dns")` with them as they are. Leave that file as it is and give luau-lsp a copy that also accepts the
alias, in place of it:

```sh
awk '{ print } $0 == "declare require: ((path: \"dns\") -> dns)" { printf "\t& ((path: \"@dns\") -> dns)\n" }' \
  native/types/dns.d.luau > dns.alias.d.luau
```

## Develop

Every check runs in the neoc module kit, the image of the NeoC version this module builds against, from the repository
root. It builds what it tests and writes reports to `bench/out/`:

```sh
kit() { docker run --rm -v "$PWD:/work" -v neoc-kit-cache:/cache ghcr.io/flying-dice/neoc-module-kit:0.3.3 "$@"; }
kit doctor --strict             # the pins and the DRY rules, as CI checks them; builds nothing
kit spec                        # bench, then every feature against the built library
kit spec --coverage --no-bench  # feature coverage: 100% of src/ lines, through the features alone
kit coverage-units              # unit coverage: 100% of src/ lines, through the unit tests alone
kit lint                        # rustfmt's default style and clippy -D warnings
kit units -- --save-baseline=before                      # instructions per call; then -- --baseline=before
```

`NEOC_REGENERATE=1 cargo test --no-default-features --lib` rewrites the declarations after an API change, and
`cargo fmt` formats in the style `lint` checks. CI runs the same checks on Linux amd64 and arm64, and the spec on macOS
for a NeoC release.

Two agent skills come with the repository (`git clone --recurse-submodules`, or `git submodule update --init` in a
clone), linked for Claude Code from `.claude/skills/`: [neoc-module-dev](.agents/skills/neoc-module-dev/SKILL.md), how to
change a module (the story first, baselines before, numbers after), and
[fd-build](.agents/skills/fd-build/SKILL.md), how to build, starting with the Gherkin in `features/` written from the user stories.

## NeoC version

This module builds against NeoC v0.3.3, pinned in four places that the kit refuses to see differ: `neoc-module` and
`neoc-module-spec` in `Cargo.toml` (`tag = "v0.3.3"`, locked in `Cargo.lock`), `ci.yml` (`native-module-ci.yml@v0.3.3`
with `neoc: 0.3.3`), `release.yml` (`native-module-release.yml@v0.3.3` with `neoc: 0.3.3`) and the kit image (`:0.3.3`,
above). To move to a newer NeoC, change all of them together and run `cargo update -p neoc-module -p neoc-module-spec`,
then regenerate the declarations and run every check. A release builds for Linux x86-64 and arm64 and macOS arm64 and
x86-64 (the targets of the reusable release workflow, which attaches `neoc-<name>-<version>-<target>.tar.gz` and its
`.sha256` to the `v<version>` release); `release.yml` needs `contents: write` and `actions: read`, as it has.

## Bring a `_legacy` repository over

For a module repository whose code was moved into a `_legacy/` folder and nothing else (the old module kept for the
port): the old code is in git history, so start from the template's files in a branch and port from the history, not
from memory. The checkout below overlays the whole template, so it is for a `_legacy`-only repository. A root that is
already ported (as [neoc-vnd-hyper](https://github.com/flying-dice/neoc-vnd-hyper), the native HTTP migration example,
is) keeps its API, behaviour and releases: wire in only the canonical structure it lacks (workflows, `.luaurc`,
`bench/kit.toml`, the pins, the declarations) by hand, and let `kit doctor --strict` name what is missing.

1. Find the move and check that nothing changed in it. With `M` the commit that moved the crate into `_legacy/`:

   ```sh
   git log --oneline -- _legacy                 # M is the oldest commit
   git diff -M --stat M^ M                      # renames only, no content change
   git show M^:src/lib.rs | diff - _legacy/src/lib.rs   # and so for every file
   ```
2. Branch, and bring in the template's files (this overwrites a root file of the same name, such as `README.md`; the
   skills are submodules and their Claude links symlinks):

   ```sh
   git switch -c native-abi
   git remote add template https://github.com/flying-dice/neoc-module-template.git
   git fetch template
   git checkout template/main -- .
   git submodule update --init
   ```
3. Rename it as [the checklist](#rename-it-into-your-module) says, with the legacy module's name. Then port: write the
   module's API in `src/lib.rs` from `_legacy/src/lib.rs` (copy any file you carry over, such as
   `cp _legacy/src/<file>.rs src/<file>.rs`, and leave `_legacy/` untouched), its unit tests as `src/<file>_tests.rs`,
   its stories as `features/*.feature`, and its operations as `bench/bench.lua`. Once the port passes every check,
   delete `_legacy/` in a commit of its own: `git show M^:<path>` keeps every file.
4. Callers change: `require("@<name>")` through a `.luaurc` alias instead of the old built-in name, and a grant by the
   library's name (`--allow <name>`). Say so in the README.
5. Set `version` in `Cargo.toml` to one not yet released: the template's `0.1.0` is a placeholder, and a module that
   already has releases keeps them, so tag the next unused `v<version>`. Running `release.yml` by hand against `main` is
   a packaging rehearsal that builds and checks the archives; it publishes only on a tag.

## Licence

MIT or Apache-2.0, at your option, as NeoC: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
