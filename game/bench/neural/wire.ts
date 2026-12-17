/** Offline inference only. Commands and action indices still arrive as JSON lines. */
import { writeSync } from 'node:fs'
import type { Side } from '../../types.ts'

type Request = { i: number; side: Side; pilot: 'net' | 'past' } & ({ row: Buffer } | { search: unknown })
type Result = { i: number; targets?: Record<Side, Buffer> }

// Reuse the largest frame in this worker. A synchronous write must finish
// before we read the next actions or reuse a byte of its storage.
let frame = Buffer.alloc(0)

export function writeReply(binary: boolean, batch: readonly Request[], results: readonly Result[], registrationPrefix = false) {
  if (!binary) {
    if (registrationPrefix) throw Error('Registration prefix transport requires binary frames')
    console.log(JSON.stringify({
      batch: batch.map(r => 'row' in r ? { ...r, row: r.row.toString('base64') } : r),
      results: results.map(r => r.targets ? { ...r, targets: {
        corp: r.targets.corp.toString('base64'), runner: r.targets.runner.toString('base64'),
      } } : r),
    }))
    return
  }
  // Length, magic, batch count and result JSON length. Each request has
  // a ten-byte header followed by the little-endian int16 row. NRW2 omits
  // the dummy target tail and, after each job's first request, both lists.
  // Only completed results can carry targets, after the result metadata.
  let bytes = 16
  for (const item of batch) {
    if (!('row' in item)) throw Error('Search requires JSON transport')
    bytes += 10 + item.row.length
  }
  const metadata = results.length ? Buffer.from(JSON.stringify(results.map(r => {
    if (!r.targets) return r
    const { corp, runner } = r.targets
    bytes += corp.length + runner.length
    return { ...r, targets: [corp.length, runner.length] }
  }))) : undefined
  bytes += metadata?.length ?? 0
  if (frame.length < bytes) frame = Buffer.allocUnsafe(Math.ceil(bytes / 65536) * 65536)
  frame.writeUInt32LE(bytes - 8, 0)
  frame.write(registrationPrefix ? 'NRW2' : 'NRW1', 4)
  frame.writeUInt32LE(batch.length, 8)
  frame.writeUInt32LE(metadata?.length ?? 0, 12)
  let at = 16
  function append(data: Buffer) {
    frame.set(data, at)
    at += data.length
  }
  for (const item of batch) {
    if (!('row' in item)) throw Error('Search requires JSON transport')
    at = frame.writeUInt32LE(item.i, at)
    at = frame.writeUInt32LE(item.row.length, at)
    at = frame.writeUInt16LE(+(item.side === 'runner') + 2 * +(item.pilot === 'past'), at)
    append(item.row)
  }
  if (metadata) append(metadata)
  for (const { targets } of results) if (targets) {
    append(targets.corp)
    append(targets.runner)
  }
  if (at !== bytes) throw Error('Invalid inference frame size')
  for (let sent = 0; sent < bytes;) {
    const n = writeSync(1, frame, sent, bytes - sent)
    if (n <= 0) throw Error('Inference pipe stopped')
    sent += n
  }
}
