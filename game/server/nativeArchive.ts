// The Rust reader runs synchronously in the same thread as its caller.
// Keep grants, database reads, semantic validators and wire redaction in
// their existing owners. No client input can select a library or a viewer.
import { createRequire } from 'node:module'
import type { Client } from 'pg'
import { recordedMessage } from '../engine/messages.ts'
import { viewerBit } from '../engine/observables.ts'
import { readPlaybackMove, type PlaybackMove } from '../engine/playbackMove.ts'
import type { PieceBindings } from '../engine/restore/positionLinks.ts'
import type { Board } from '../engine/playbackDelta.ts'
import type { Side } from '../types.ts'
import { branchFrames, visitBranch } from './archiveBranch.ts'
import { archiveProjection, projectedBoardReader, verifiedBoards, type ArchiveBase, type Archived } from './boardStorage.ts'
import type { Step } from './recording.ts'
import type { Decision } from './timeline.ts'
import { archiveSlice } from './queues.ts'
import { archiveYield, traceStep, traceSync, verificationTotals } from './tracing.ts'
import { check } from './validation.ts'

type Header = Pick<Archived, 'playback' | 'caption' | 'offer' | 'build'>
type Row = Pick<Step, 'rev' | 'parent' | 'frame'>
type Projected = [Header, number?, number?]
type Recovered = [Header, ArchiveBase['state']?, PieceBindings?]
type Batch<T> = [T[], Board[], number, number, number]
type Library = {
  symbols: {
    trace7_archive_open(viewer: number): number
    trace7_archive_read(reader: number, input: Buffer, length: number, last: number): number
    trace7_archive_response(reader: number): number
    trace7_archive_close(reader: number): void
  }
  toBuffer(address: number, offset: number, size: number): Buffer
}

function load(path: string): Library {
  const { dlopen, toBuffer } = createRequire(import.meta.url)('bun:ffi')
  const { symbols } = dlopen(path, {
    trace7_archive_open: { args: ['u8'], returns: 'ptr' },
    trace7_archive_read: { args: ['ptr', 'buffer', 'u32', 'u8'], returns: 'i32' },
    trace7_archive_response: { args: ['ptr'], returns: 'ptr' },
    trace7_archive_close: { args: ['ptr'], returns: 'void' },
  })
  return { symbols, toBuffer }
}

const library = process.versions.bun && process.env.TRACE7_NATIVE_ARCHIVE
  ? load(process.env.TRACE7_NATIVE_ARCHIVE) : undefined
const broken = 'This recording is incomplete.'

// Re-read from the opening for historical JS strings or positions outside
// native scratch limits. A checksum failure is never a partial success.
export class UnsupportedArchive extends Error {}

function open<T extends Projected | Recovered>(lib: Library, viewer: number) {
  const api = lib.symbols
  const reader = api.trace7_archive_open(viewer)
  check(reader, broken)
  return {
    close() { api.trace7_archive_close(reader) },
    read(rows: Row[], last: boolean) {
      const size = rows.reduce((n, row) => n + 12 + row.frame.length, 0)
      if (size > 8 * 1024 * 1024) throw new UnsupportedArchive()
      const input = Buffer.allocUnsafe(size)
      let at = 0
      for (const { rev, parent, frame } of rows) {
        check(Number.isInteger(rev) && Number.isInteger(parent), broken)
        input.writeInt32LE(rev, at)
        input.writeInt32LE(parent, at + 4)
        input.writeInt32LE(frame.length, at + 8)
        input.set(frame, at + 12)
        at += 12 + frame.length
      }
      const length = api.trace7_archive_read(reader, input, size, Number(last))
      if (length === -1) throw new UnsupportedArchive()
      check(length !== -2, 'This recording lacks that perspective')
      check(length > 0, broken)
      // The library owns these bytes until the next read or close. Only
      // ordinary JS objects escape this synchronous call.
      const json = lib.toBuffer(api.trace7_archive_response(reader), 0, length).toString()
      const [result, pool, verified, elapsed, digest]: Batch<T> = JSON.parse(json)
      check(result.length === rows.length, broken)
      const stats = verificationTotals()
      if (stats) {
        stats.verified_steps += verified
        stats.verify_us += elapsed
        stats.digest_us += digest
      }
      for (const [header] of result) {
        const move = readPlaybackMove(header.playback)
        if (viewer) header.playback = move
        if (header.caption !== undefined) recordedMessage(header.caption)
      }
      return { result, pool }
    },
  }
}

// Only the destination is materialized. On a failed batch the existing
// checked reader provides the exact first mismatch and per-build diagnosis.
export function recoverBranch(path: Step[]) {
  if (!library) return
  const reader = open<Recovered>(library, 0)
  try {
    for (let i = 0; i < path.length; i += 64) {
      const last = i + 64 >= path.length
      const { result } = reader.read(path.slice(i, i + 64), last)
      if (last) {
        const [stored, state, bindings] = result.at(-1)!
        check(state, broken)
        const base = { rev: path.at(-1)!.rev, state, boards: verifiedBoards(state) }
        return { base, stored, bindings }
      }
    }
  } catch {
    return
  } finally {
    reader.close()
  }
}

// One batch emits each visible array or object once, after its children.
// Negative integers are backward references and negative scalar values
// travel inside a singleton array. Reset the pool at every batch boundary.
function resolve(value: unknown, pool: Board[], index: number) {
  if (typeof value === 'number' && value < 0) {
    const target = -1 - value
    check(Number.isInteger(target) && target < index, broken)
    return pool[target]
  }
  return Array.isArray(value) ? value[0] : value
}

function decode(pool: Board[]) {
  for (let i = 0; i < pool.length; i++) {
    const node = pool[i]
    if (Array.isArray(node)) {
      for (let j = 0; j < node.length; j++) node[j] = resolve(node[j], pool, i)
    } else {
      for (const key of Object.keys(node)) node[key] = resolve(node[key], pool, i)
    }
  }
}

export async function visitPlayback(db: Client, id: string, path: Decision[], perspective: Side | 'omni',
  visit: (step: Decision, move: PlaybackMove, board: () => ArchiveBase['boards']['corp'], at?: number) => void, native: boolean) {
  if (!library || !native) {
    const project = archiveProjection(perspective)
    return visitBranch(db, id, path, (step, saved, base) =>
      visit(step, readPlaybackMove(saved.playback), () => project(saved, base), base.state.recordedAt))
  }
  const validate = projectedBoardReader()
  const reader = open<Projected>(library, viewerBit[perspective])
  try {
    for (let i = 0; i < path.length; i += 64) {
      const links = path.slice(i, i + 64)
      const rows = await branchFrames(db, id, links)
      function expand(from: number, batch: Row[]) {
        const { result, pool } = reader.read(batch, i + from + batch.length >= path.length)
        decode(pool)
        for (let j = 0; j < result.length; j++) {
          const [saved, index, at] = result[j]
          visit(links[from + j], saved.playback, () => {
            check(index !== undefined && pool[index], broken)
            return validate(pool[index])
          }, at)
        }
      }
      // Keep the same read/trace granularity as the JS branch cursor. When
      // inline, allow live commands to run between short synchronous calls.
      const pause = archiveSlice(archiveYield)
      if (!pause) traceSync('game.expand', () => expand(0, rows))
      else await traceStep('game.expand', async () => {
        for (let offset = 0; offset < rows.length; offset += 16) {
          await pause()
          expand(offset, rows.slice(offset, offset + 16))
        }
      })
    }
  } finally {
    reader.close()
  }
}
