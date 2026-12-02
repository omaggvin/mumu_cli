# mumu_cli

Standalone, strongly-typed Rust library for controlling MuMu Player via `MuMuManager.exe`.

## Execution boundary

`mumu_cli` must work locally on Windows, from remote callers (e.g. Linux/macOS over SSH), and in offline fixture tests. Command building and output parsing therefore run against a swappable runner boundary (`args -> output`): the runner owns locating and invoking `MuMuManager.exe`, and paths passed to `MuMuManager.exe` are Windows host paths rather than assumed-local files.

## State boundaries

- **Live emulator state** (running, stopped, renamed, deleted) lives in Windows/MuMu outside Rust and can change at any time from the UI, a crash, or another process. `mumu_cli` does not own or track this across calls; `info` only returns a point-in-time snapshot.
- **Command and query structure** (valid flag combinations, single-slot vs multi-slot target, valid setting values) is purely inside Rust, where enums, newtypes, traits, and typestate are airtight.
- **Runner / transport state** (e.g. an open SSH session or the path to `MuMuManager.exe`) belongs to whatever `Runner` implementation is plugged in, not to the core command/parsing layer.

## Observed `MuMuManager.exe` quirks

- Can exit `0` while returning a non-zero JSON `errcode` / `error_code`.
- `info` and `setting` return a bare JSON object for 1 slot and an index-keyed map for >1 (including `--vmindex all` on a 1-slot host).
- `import --number` is a repeat count, not a target slot index; `import` always allocates new slot(s).
- `export` overwrites `player_name` on the exported slot.
- `delete` can exit non-zero while still succeeding asynchronously.

## Principles

> the type system and naming should represent what its ideomatic to have them reperesent. you should feel the squeeze to name and type design intelligently in a way that needs no or less documentation.

> absolutely no comments or documentation at all in the rust for the time being. After entire crate is done and we determined our type system and names communicate what its propper for it to communicate(especially for symbol names there is such a thing as too much communication. absolutely. its about whats clean). then we are gonna consider solution to documenting.

> avoid creating semantic debt in md files. be very carefull about what you write down anywhere. remember the cost of maintaining it and of having to search thrue more stuff to find other stuff you need.
