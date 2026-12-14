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

Replies and exit codes:

- A whole-command failure exits non-zero (`127` for usage and slot errors; `106`, `110`, `112`, `244` seen with codes `60010`, `60014`, `60016`, `500`) with `{"errcode", "errmsg"}` on stdout; stderr stays empty. `info` and `upgrade` spell the fields `error_code` / `error_msg`.
- A multi-slot command puts each slot's failure under that slot's key. On exit `0` the other slots were served. `control` and `clone` naming a missing slot exit `127` and serve none of the slots, including the ones they mark `0`.
- A single-index selector gets a bare JSON object and a list gets an index-keyed map, including `0,0`. `--vmindex all` returns a keyed map on a multi-slot host and a bare object on a 1-slot host.
- An acknowledgment (`errcode` 0) can come back for a slot that does not exist: `control show_window` in a multi-slot call, `tool func`, `shortcut delete`.

Slots:

- `info` reports `adb_host_ip`, `adb_port`, `pid`, `player_state`, `launch_time`, `vt_enabled` and the launch error fields only for a running slot; `player_state` walks `starting_vm`, `starting_renderer`, `starting_rom`, `start_finished`; `main_wnd` and `render_wnd` appear after `starting_renderer`, and `pid` changes during early boot.
- `create` and `clone` reply with a map keyed by the new slot indexes, and `info` can lag behind that reply. `create --vmindex` on an existing index reports success and changes nothing.
- A refused `clone` replies keyed by the source indexes where a successful one replies keyed by the new ones.
- `import --number` is a repeat count; `import` always allocates new slot(s), names each after its file, and leaves a slot behind for a file it fails on (`60010`).
- `export` creates a missing directory, appends `_<index>` to the file name in a multi-slot call, and overwrites `player_name` on the exported slot with the slot's name. `rename` changes the `info` name and leaves `player_name` alone.
- `delete` and `export` of a missing slot answer `-201 player not running`; `upgrade --status` answers `idle` for one. `delete` can exit non-zero while still succeeding asynchronously.
- `control launch`, `shutdown` and `restart` acknowledge before the state changes; `restart` launches a stopped slot. `control --version` accepts any value.
- `control layout_window` replies with the window it finds after applying the arguments (it clamps small sizes) and with zeros when the slot has no window.
- `control app info` for several slots returns acknowledgments without app data. `sh` for several slots prints `### mumu-N ###:` text blocks, `adb` prints unusable output.
- `control app launch` / `close` / `uninstall` of a missing package, `tool func` with an unknown name, `tool cmd` with an unknown command and `simulation` with an unknown key all report success. `tool downcpu --cap 0` answers `500`.
- `simulation` replies with the value it holds after the write: empty for a slot that does not exist.
- `sh` returns plain text and exits `0` even when the inner command fails; `adb --cmd` passes its text to `adb.exe` (so `shell getprop …`, where the help says `getprop …`) with its raw output and exit code.

Settings:

- A `setting` write echoes the requested value, which can differ from the stored one: `screen_brightness` and the custom resolution keys clamp to their limits, `max_frame_rate` above 2147483647 stores `0`, fractions are cut, and the `net_bridge_*` address keys store `0.0.0.0` or nothing without the bridge driver.
- A write with several keys silently drops an unknown key and a key whose value it rejects; a write of one such key fails.
- An empty value or `__null__` restores a key's default, which is empty for some keys.
- Numeric values read back as `N.000000` for resolution and memory keys and as `N` elsewhere; writes accept plain integers.
- `performance_cpu.custom` and `performance_mem.custom` must come from the host's `performance_cpu.list` / `performance_mem.list`.
- Global `phone_*` values are generated anew on every read. A slot that never started has no `device_thumbnail`.

## Checks

- `cargo test --workspace` on stable.
- `cargo verus verify -p mumu_protocol --fwd-verus-args-to roots -- --no-cheating`, with the Verus release matching the pinned `vstd` version (0.2026.11.29, Rust 1.100.0).
- `MUMU_SSH_HOST=<host> MUMU_SSH_MANAGER=<path> cargo test -p mumu_cli --test live -- --ignored the_help read_only` compares the live `--help` pages and setting keys with `tests/fixtures/<version>/` and runs read-only commands.
- Adding `MUMU_SSH_SCRATCH=<new host directory>` and the filter `disposable` runs the write test: it creates, drives and deletes its own slots and that directory, and needs a POSIX shell behind ssh.
- `tests/coverage.rs` fails when a subcommand or flag in the help fixture has no command, and the unit tests in `setting/command.rs` fail when a setting key has no type.
- Typed from help alone, never run live: `sort`, `driver`, `log`, `main launch` / `close` / `kill`, `main engine install` / `cancel`, a real `upgrade`, global setting writes, `setting --vmindex all`, and network bridging.

## Verus

- A type with a numeric range keeps its fields private, declares the range as a `#[verifier::type_invariant]` inside `verus!`, and is built through a fallible `new`; public functions carry no `requires`. Its contracts state the range and that the value given to `new` is the value its accessors return.
- A module that defines such a type contains only verified code; serde conversions and other glue live in a neighbouring module.
- Loop-free functions use `#[verus_verify]` / `#[verus_spec]` on plain Rust; a function whose loop needs an invariant goes inside `verus!`.
- Serde derives on a verified type are declared with `#[verus_verify(external_derive(...))]`, and a constrained type deserializes through `try_from`.

## Principles

> the type system and naming should represent what its ideomatic to have them reperesent. you should feel the squeeze to name and type design intelligently in a way that needs no or less documentation.

> absolutely no comments or documentation at all in the rust for the time being. After entire crate is done and we determined our type system and names communicate what its propper for it to communicate(especially for symbol names there is such a thing as too much communication. absolutely. its about whats clean). then we are gonna consider solution to documenting.

> avoid creating semantic debt in md files. be very carefull about what you write down anywhere. remember the cost of maintaining it and of having to search thrue more stuff to find other stuff you need.
