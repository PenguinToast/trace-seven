// Offline only. Pipe stdout to verifyFacts.mjs after collecting audit_recordings
// JSON lines. Never pass a partial list to the historical comparison.
import { readFileSync } from 'node:fs'

// Only reviewed divergences in legal play or observed state can fall back
// to playback. A loader error, a panic or an exhausted search must stop us.
const mismatches = new Set([
  'offer', 'ambiguous', 'actor', 'phase', 'turn', 'winner', 'outcome', 'mark',
  'funding question', 'archives pick', 'run target', 'run credits', 'tags', 'bad publicity',
  'credits', 'clicks', 'points', 'advancement', 'agenda', 'hostedBadPub', 'badPub',
  'credit', 'power', 'virus', 'rez state', 'server count', 'server id', 'temporary ice',
  'deck depth', 'deck order', 'hand print', 'discard print', 'scored print', 'other print',
  'other count', 'rig print', 'ice print', 'root print', 'hosted print', 'missing child',
])

const count = n => Number.isSafeInteger(n) && n >= 0

function lines(path, name) {
  let text
  try { text = readFileSync(path, 'utf8') } catch { throw Error(`Cannot read ${name}`) }
  if (!text.endsWith('\n')) throw Error(`Empty or truncated ${name}`)
  return text.split(/\r?\n/).slice(0, -1)
}

function check(manifest, results) {
  const pending = new Set()
  for (const [i, line] of lines(manifest, 'manifest').entries()) {
    const index = Number(line)
    if (!/^\d+$/.test(line) || !count(index)) throw Error(`Invalid manifest line ${i + 1}`)
    if (pending.has(index)) throw Error(`Duplicate manifest ordinal ${index}`)
    pending.add(index)
  }

  const ordinals = [...pending]
  const fallback = new Set()
  const totals = { total: pending.size, expired: 0, checkpoint: 0, seeded: 0, recorded: 0,
    playbackReconstructed: 0, multiplePaths: 0, witnessOnly: 0, frames: 0 }
  for (const [i, line] of lines(results, 'audit results').entries()) {
    let row
    try { row = JSON.parse(line) } catch { throw Error(`Malformed audit line ${i + 1}`) }
    if (!count(row?.index)) throw Error(`Invalid audit index on line ${i + 1}`)
    const { index, mode, length, siblings, family, error } = row
    if (!pending.delete(index)) throw Error(`Duplicate or unexpected audit ordinal ${index}`)
    if (mode === 'expired') {
      if ('error' in row || 'length' in row) throw Error(`Invalid expired record ${index}`)
      totals.expired++
      continue
    }
    if (!count(length) || !length || !count(siblings) || typeof family !== 'string' || !family)
      throw Error(`Incomplete audit record ${index}`)
    totals.frames += length + siblings
    if (mode === 'checkpoint') {
      if ('error' in row) throw Error(`Checkpoint failed at ordinal ${index}`)
      totals.checkpoint++
      continue
    }
    if (mode !== 'seeded' && mode !== 'recorded') throw Error(`Unknown audit mode at ordinal ${index}`)
    totals[mode]++
    if ('error' in row) {
      // A final outcome mismatch happens after the last transition.
      if (!mismatches.has(error) || 'shuffles' in row ||
          (error !== 'outcome' && (!count(row.rev) || typeof row.kind !== 'string' || !row.kind)))
        throw Error(`Fatal or unrecognized audit failure at ordinal ${index}`)
      fallback.add(index)
    } else {
      // Frontier::finish writes shuffles even when no shuffle was necessary.
      if (!count(row.shuffles) || 'rev' in row ||
          ('compatiblePaths' in row && (!count(row.compatiblePaths) || !row.compatiblePaths)))
        throw Error(`Incomplete replay result at ordinal ${index}`)
      const { compatiblePaths, reconstruction } = row
      if (reconstruction === 'witness-only') {
        if ('compatiblePaths' in row) throw Error(`Unexpected path count at ordinal ${index}`)
        totals.witnessOnly++
      } else {
        const label = compatiblePaths > 1 ? 'plausible' : compatiblePaths === 1 ? 'one-survivor' : undefined
        if (label !== reconstruction) throw Error(`Invalid path evidence at ordinal ${index}`)
        if (compatiblePaths > 1) totals.multiplePaths++
      }
      totals.playbackReconstructed++
    }
  }
  if (pending.size) throw Error(`Missing ${pending.size} audit results`)
  console.error(JSON.stringify({ ...totals, needsHistoricalVerification: fallback.size }))
  for (const index of ordinals) if (fallback.has(index)) console.log(String(index).padStart(5, '0'))
}

try {
  if (process.argv.length !== 4) throw Error('Usage: node checkReplayAudit.mjs MANIFEST RESULTS.jsonl')
  check(process.argv[2], process.argv[3])
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
}
