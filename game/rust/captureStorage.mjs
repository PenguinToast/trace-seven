// From game/, supply a new directory or an empty one from mktemp -d.
// ./with-bun bun --no-env-file --no-install rust/captureStorage.mjs DIRECTORY [--expanded]
// Both streams contain i32 revision, i32 parent, u32 payload length (LE),
// then the payload. Each opening has revision 0 and parent -1.
import { closeSync, lstatSync, mkdirSync, openSync, readdirSync, writeSync } from 'node:fs'
import { join } from 'node:path'
import { parseArgs } from 'node:util'

const { positionals, values } = parseArgs({ allowPositionals: true, options: { expanded: { type: 'boolean' } } })
if (positionals.length !== 1) throw Error('Expected DIRECTORY [--expanded]')
const [dir] = positionals
mkdirSync(dir, { mode: 0o700, recursive: true })
const info = lstatSync(dir)
if (!info.isDirectory() || (process.getuid && (info.uid !== process.getuid() || info.mode & 0o077)) || readdirSync(dir).length)
  throw Error('Use a fresh, private directory for the storage capture')

// Bind no native components, even when invoked from a worker environment.
for (const key of Object.keys(process.env)) if (key.startsWith('TRACE7_NATIVE_')) delete process.env[key]
const { Match } = await import('../engine.ts')
const { engineGames } = await import('../bench/engineGames.mjs')
const { playedMove, resolvedMove } = await import('../engine/playbackMove.ts')
const { archiveStep, positionRecord, readStored, storageVersion } = await import('../server/boardStorage.ts')
if (storageVersion !== 3) throw Error('Expected the TypeScript v3 writer')

let extra
if (values.expanded) {
  const { matchups } = await import('../bench/neural/decks.ts')
  const varied = matchups('varied')
  extra = [varied.map(([corp]) => corp), varied.map(([, runner]) => runner)]
}

function write(fd, bytes) {
  for (let n = 0; n < bytes.length;) {
    const count = writeSync(fd, bytes, n, bytes.length - n)
    if (!count) throw Error('Short write')
    n += count
  }
}

const header = Buffer.alloc(12)
function append(fd, rev, parent, bytes) {
  header.writeInt32LE(rev, 0)
  header.writeInt32LE(parent, 4)
  header.writeUInt32LE(bytes.length, 8)
  write(fd, header)
  write(fd, bytes)
}

const v3 = openSync(join(dir, 'v3.bin'), 'wx', 0o600)
let raw, positions = 0, capped = 0, games = 0
try {
  raw = openSync(join(dir, 'inputs.raw'), 'wx', 0o600)
  for (const { args, trace, winner } of engineGames(['full'], extra)) {
    games++
    const game = new Match(...args)
    let previous, frame, rev = 0
    function record(playback) {
      frame = game.frame()
      if (!frame.corp || !frame.runner || !frame.omni || !frame.spectator) throw Error('Missing seat view')
      const row = { frame, menu: game.menu(), build: 'bench', recordedAt: 1800000000000 }
      const { bytes, base } = archiveStep(row, playback, rev, previous, game)
      // Reuse the exact stored header and live state before the next move
      // can mutate any objects still referenced by the projected views.
      const input = Buffer.from(JSON.stringify(positionRecord(rev, base.state, readStored(bytes))))
      const parent = previous?.rev ?? -1
      append(v3, rev, parent, bytes)
      append(raw, rev, parent, input)
      previous = base
      rev++
      positions++
    }
    record({ kind: 'opening' })
    for (const key of trace) {
      const seat = game.actingSeat
      const played = playedMove(frame[seat], key)
      record(resolvedMove(played, game.apply(seat, key)))
    }
    if (game.winner !== winner) throw Error('Outcome changed for ' + args[0])
    if (!winner) capped++
  }
} finally {
  closeSync(v3)
  if (raw !== undefined) closeSync(raw)
}
console.log(JSON.stringify({ games, capped, positions }))
