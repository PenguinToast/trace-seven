# Archive reader

The Bun worker loads `TRACE7_NATIVE_ARCHIVE` from the Rust server's build.
Node and standalone TypeScript retain the reference reader. All readers
accept T7 v3 bytes, including pre-timestamp positions. Rust also handles
v4 [CBOR](src/packed.rs) and v5 [Postcard](src/native.rs) in the same
branch. The Bun worker uses the Rust decoder for a single binary
row as well as entire branches. No database rewrite is required. The v3
logical fields, checksum and delta rules apply to all envelopes.

Each branch owns its inflater, immutable state and cache. Delta edits clone
only changed paths. The custom Serde visitor preserves the writer's integer
key order, UTF-16 string ordering and JavaScript number formatting for the
SHA-256 check. Cold recovery materializes just the verified destination.
Playback verifies every displayed position and projects one authorized
perspective. Preference rows advance the state without emitting a step.
Per-batch references reuse previously projected objects within that branch.
The worker still checks move and caption semantics, masks wire handles and
enforces grants.

The native limits are 1 MiB per inflated row and 8 MiB each for input
batches, state weight, cached canonical bytes and response batches. For
larger archives or historical strings containing isolated UTF-16 surrogates,
playback discards partial output and runs the checked reference reader from
the opening. A failed recovery also reruns that reader for the existing
per-build mismatch diagnosis.

## Format compatibility

A Rust-launched worker pairs the archive library with the writer and defaults
to CBOR maps and fast zlib compression. The same choice applies to retained
replays when the worker strips the engine and pending offer. Set
`TRACE7_STORAGE_FORMAT=cbor`, `json` or `postcard` to select future writes.
Standalone clients without a paired worker keep writing v3 JSON. Changing
the writer leaves existing rows untouched. Use the Rust reader for any
database containing binary rows, including for maintenance and preflight.

The physical version selects the codec. Every supported codec decodes to a
logical `formatVersion` of 3. The v4 and v5 [dictionary](packedKeys.json)
has exactly 224 permanent entries. New field names travel as UTF-8 text.
Readers reject unknown integer indices and duplicate map keys, including
literal names that collide with dictionary entries.

- Optional top-level metadata can be ignored. The map writer and compactor
  preserve it. Never put credentials or gameplay requirements there.
- The [digest fields](src/wire.rs) match the [worker's position record](../../server/boardStorage.ts).
  The digest covers the complete reconstructed state, including extensions
  unknown to this build. Changing an optional envelope hint leaves the digest
  unchanged. Changing a nested state field invalidates the digest.
- A required extension must be declared in the envelope's `requires` list.
  Current readers accept only an absent or empty list. Incompatible changes
  to existing semantics or the digest require a new logical format version.
  Readers reject unsupported versions and requirements before using a row.
- Postcard's header is positional. For a new header field that it cannot
  express, the worker writes the entire row as v3 JSON. Never drop a field
  just to make a row fit a codec.

[Storage checks](../checkStorage.mjs) compare each decoded record and
verify every step of alternating branches in both directions. They also
check raw and compressed truncation, trailing bytes, metadata and state
extensions, and mixed-format compaction. See [benchmark commands](../PERFORMANCE.md).

## Native recovery

`trace7_archive::MatchHistory` reads the same frames directly in Rust, with
no worker or database dependency. Give each match branch its own history.
Append records in parent order starting at revision 0 with parent −1. Pass
the complete T7 frame, including the prefix. Revisions may have gaps
after a rewind.

```rust
use trace7_archive::{MatchHistory, Viewer};

let mut history = MatchHistory::new();
for row in rows {
    history.push(row.rev, row.parent, &row.bytes)?;
}
let opening = history.position(0)?.project(Viewer::Corp)?;
let latest = history.head()?.project(Viewer::Corp)?;
```

The native history verifies every revision including preferences, checks
the engine envelope and all nested audience masks, and retains immutable
positions with shared subtrees. A failed append leaves the previous head
intact. Exact revision and audience lookups return errors for absent data.
The worker uses the same cursor in streaming mode and keeps only the head.

[`Runtime::load`](src/runtime.rs) resolves the handles and snapshots for
each physical card, shared counter and installation records, suspended
choices, effect owners and timing state. On cold recovery the worker gets
three indices per card in saved key order. They identify the host, marks
and counter owners. A missing host has index -1. Rust derives these links
from a verified position. They never enter a saved record or seat response.
The worker still verifies the print registry and deal, allocates fresh
mutable cards, reattaches effects and checks the resulting offer. An
unsupported native image goes through the checked compatibility reader.

Only ingest trusted recording data. SHA-256 detects corruption and does
not authenticate a recording or grant access. Authorize the viewer first.
`Position::project` returns a compact Corp, Runner or spectator board with
hidden hand and access handles masked. A Runner's own deck search can
retain a handle if the engine confirms ownership. Keep `trusted_omni()`
and `engine()` private. These expose deck order and other hidden data.
Compacted positions can lack the engine image. Resuming executable rules
also requires verifying the match's seed, decks and game-specific links.

Run `cargo test --locked --release -p trace7-archive` in `game/rust` to
read the checked-in Brotli fixtures without Bun. They cover 1,658
positions on 1,412 branches, both player views, the trusted view, and
41 spectator views. Tests also cover corruption, gapped history, missing
perspectives and disclosure of private card handles.

## Live visibility

`engine/visibility.ts` binds the same library using the recording's four
viewer bits. Each worker computes fixed privileges once for the eight
viewer and player combinations. A per-card call receives only the viewer,
owner, zone and orientation or memory flags. It distinguishes the current
face from a remembered installation. Hidden hand slots and deck counts are
still built in the engine. A Runner's temporary HQ view also requires an
access during the current breach. Revealing a grip still requires an active
card modifier. The server checks spectator and full-information grants
before selecting a view.

## Checking compatibility and cost

Run from `game/` on macOS. Use `.so` on Linux. Omit the round count to run
only the compatibility checks.

```sh
(cd rust && cargo test -p trace7-archive && cargo build --release -p trace7-archive)
TRACE7_NATIVE_ARCHIVE="$PWD/rust/target/release/libtrace7_archive.dylib" \
TRACE7_ARCHIVE_ROUNDS=15 ./with-bun bun rust/archive/parity.mjs
```

The frozen corpus compared 1,412 recovered branches and 21 serialized
playbacks across Corp, Runner and omniscient views. The script also checks
corruption and a compatibility retry during the last batch.

Local medians in milliseconds of worker CPU for the longest branch (167
steps), alternating readers after four warmups over 15 measured rounds,
exclude database reads, engine restoration, transport and gzip.

| Operation | Bun | Rust reader with Bun bridge |
| --- | ---: | ---: |
| Corp playback | 20.64 | 15.18 |
| Runner playback | 23.26 | 17.19 |
| Omniscient playback | 25.33 | 17.81 |
| Recover archive destination | 5.03 | 4.91 |

Keep live observable merging next to the engine's in-memory views until
those views originate in Rust. In a four-game `bench/engineTiming.mjs` trace
of 685 positions, serializing all four views for native merging transferred
30.4 MB. Merging first in JS produced 10.2 MB. Even skipping the return
parse to model a fused writer, the prototype took 299 ms vs 165 ms for
JS merging and encoding (median of five warm runs). Both produced identical
recording bytes.

### Retained transcript entries

During live saves, the worker checks a retained line against the exact
snapshot from that seat in its immediate parent. It compares every nested
field including the private cause. Each new line passes validation and its
detached compact form is frozen before reuse. The alignment key omits the
cause so captions can line up across seats while each seat keeps its own
disclosure. A cold parent has no cache.

The Rust writer looks for a shifted window before parsing its entries again.
It reuses an index only after matching the entire value byte for byte.
It also checks for a rolling delta before writing nested edits that a roll
would discard. Run `rust/record/check.mjs` with `TRACE7_NATIVE_RECORD` and
the same trace to compare each inflated row with the reference writer and
read a branch alternating both writers.

On the four-game trace, enabling these optimizations with both native
libraries loaded gave the following local medians of worker CPU in
milliseconds. Each pair used the same moves. Runs alternated order for
seven measured pairs after two warmups. Totals exclude database and network
work. The compressed output matched the earlier native writer byte for byte.

| Work across all four games | Before | After |
| --- | ---: | ---: |
| First four saves | 2.63 | 2.52 |
| 681 subsequent saves | 899 | 696 |
| Whole games including moves, projections and saves | 1,312 | 1,088 |

### Live projection comparison

For live compatibility, capture a single trace with
`./with-bun bun bench/engineTiming.mjs capture > /tmp/trace.json`, then run
`hash` and `record` with that file as the second argument, both with and
without the library. The visibility change preserved the hashes for 681
four-view updates, 1,959 single-seat updates and all 685 saves. A local
alternating worker comparison after five warmups showed no additional
projection cost. Median worker CPU over 13 runs was 0.40 and 0.39 ms for
the four initial boards, 151 and 144 ms for all four-view updates and 79
and 71 ms for all single-seat updates respectively (JS then Rust).
