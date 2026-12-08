# mumu_cli

Standalone, strongly-typed Rust library for controlling MuMu Player via `MuMuManager.exe`.

## Execution boundary

`mumu_cli` must work locally on Windows, from remote callers (e.g. Linux/macOS over SSH), and in offline fixture tests. Command building and output parsing therefore run against a swappable runner boundary (`args -> output`): the runner owns locating and invoking `MuMuManager.exe`, and paths passed to `MuMuManager.exe` are Windows host paths rather than assumed-local files.

## State boundaries

- **Live emulator state** (running, stopped, renamed, deleted) lives in Windows/MuMu outside Rust and can change at any time from the UI, a crash, or another process. `mumu_cli` does not own or track this across calls; `info` only returns a point-in-time snapshot.
- **Command and query structure** (valid flag combinations, single-slot vs multi-slot target, valid setting values) is purely inside Rust, where enums, newtypes, traits, and typestate are airtight.
- **Runner / transport state** (e.g. an open SSH session or the path to `MuMuManager.exe`) belongs to whatever `Runner` implementation is plugged in, not to the core command/parsing layer.

## Observed `MuMuManager.exe` quirks

Observed on 6.8.9.0. `nx_main/mumu-cli.exe` is a byte-identical copy of `MuMuManager.exe`.

- A whole-command failure exits `127` with `{"errcode", "errmsg"}` on stdout; stderr stays empty. `info` and `upgrade` spell the fields `error_code` / `error_msg`.
- A multi-slot command exits `0` and puts each slot's failure under that slot's key.
- `info` and `setting` return a bare JSON object for a single-index selector and an index-keyed map for a list, including `0,0`. `--vmindex all` returns a keyed map on a multi-slot host and a bare object on a 1-slot host.
- `info` reports `adb_host_ip`, `adb_port`, `pid`, `player_state`, `launch_time`, `vt_enabled` and the launch error fields only for a running slot; `main_wnd` and `render_wnd` appear after `starting_renderer`, and `pid` changes during early boot.
- A `setting` write echoes the requested value, which can differ from the stored one (`screen_brightness` 500 echoes `500` and stores `100`; `resolution_width.custom` `1000.5` echoes `1000.5` and stores nothing). A write with several keys silently drops an unknown key.
- Numeric `setting` values read back as `N.000000` for slot resolution keys and as `N` for brightness and global keys; writes accept plain integers.
- `control app launch` / `uninstall` of a missing package, `tool func` with an unknown name, `tool downcpu` outside 1-100 and `simulation` with an unknown key all report success.
- `create` replies with a map keyed by the new slot index.
- `sh` returns plain text and exits `0` even when the inner command fails; `adb --cmd` passes through to `adb.exe` with its raw output and exit code.
- `import --number` is a repeat count, not a target slot index; `import` always allocates new slot(s).
- `export` overwrites `player_name` on the exported slot.
- `delete` can exit non-zero while still succeeding asynchronously.

## Checks

- `cargo test --workspace` on stable.
- `cargo verus verify -p mumu_protocol --fwd-verus-args-to roots -- --no-cheating`, with the Verus release matching the pinned `vstd` version (0.2026.11.29, Rust 1.100.0).
- `MUMU_SSH_HOST=<host> MUMU_SSH_MANAGER=<path> cargo test -p mumu_cli --test live -- --ignored` runs read-only commands against a live manager.

## Verus

- A type with a numeric range keeps its fields private, declares the range as a `#[verifier::type_invariant]` inside `verus!`, and is built through a fallible `new`; public functions carry no `requires`.
- A module that defines such a type contains only verified code; serde conversions and other glue live in a neighbouring module.
- Loop-free functions use `#[verus_verify]` / `#[verus_spec]` on plain Rust; a function whose loop needs an invariant goes inside `verus!`.
- Serde derives on a verified type are declared with `#[verus_verify(external_derive(...))]`, and a constrained type deserializes through `try_from`.

## Principles

> the type system and naming should represent what its ideomatic to have them reperesent. you should feel the squeeze to name and type design intelligently in a way that needs no or less documentation.

> absolutely no comments or documentation at all in the rust for the time being. After entire crate is done and we determined our type system and names communicate what its propper for it to communicate(especially for symbol names there is such a thing as too much communication. absolutely. its about whats clean). then we are gonna consider solution to documenting.

> avoid creating semantic debt in md files. be very carefull about what you write down anywhere. remember the cost of maintaining it and of having to search thrue more stuff to find other stuff you need.
