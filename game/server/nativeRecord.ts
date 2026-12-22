import { createRequire } from 'node:module'
import type { ArchiveBase } from './boardStorage.ts'

type RecordBytes = (previous: Buffer, size: number, input: Buffer, length: number, out: Buffer, capacity: number) => number

function writer(path: string) {
  const { dlopen } = createRequire(import.meta.url)('bun:ffi')
  const encode: RecordBytes = dlopen(path, {
    trace7_record: { args: ['buffer', 'u32', 'buffer', 'u32', 'buffer', 'u32'], returns: 'u32' },
  }).symbols.trace7_record
  const out = Buffer.alloc(1024 * 1024)
  const tips = new WeakMap<ArchiveBase['state'], Buffer>()
  return (record: { state: ArchiveBase['state'] }, previous?: ArchiveBase['state']) => {
    // The prior buffer captured this exact position at the time of writing.
    // A recovered or evicted parent supplies its own database state.
    const input = Buffer.from(JSON.stringify(record))
    const prior = previous && (tips.get(previous) ?? Buffer.from(JSON.stringify({ state: previous })))
    const size = encode(prior ?? input, prior?.length ?? 0, input, input.length, out, out.length)
    if (!size) return
    if (input.length <= 128 * 1024) tips.set(record.state, input)
    return Buffer.from(out.subarray(0, size))
  }
}

export const nativeRecord = process.versions.bun && process.env.TRACE7_NATIVE_RECORD
  ? writer(process.env.TRACE7_NATIVE_RECORD) : undefined
