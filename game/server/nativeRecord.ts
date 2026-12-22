import { createRequire } from 'node:module'
import type { ArchiveBase } from './boardStorage.ts'
import { nodeCodec } from './nodeCodec.ts'

type RecordBytes = (previous: Buffer, size: number, input: Buffer, length: number, out: Buffer, capacity: number) => number

function bunEncoder(path: string) {
  const { dlopen } = createRequire(import.meta.url)('bun:ffi')
  const encode: RecordBytes = dlopen(path, {
    trace7_record: { args: ['buffer', 'u32', 'buffer', 'u32', 'buffer', 'u32'], returns: 'u32' },
  }).symbols.trace7_record
  const out = Buffer.alloc(1024 * 1024)
  return (previous: Buffer, input: Buffer) => {
    const size = encode(previous.length ? previous : input, previous.length, input, input.length, out, out.length)
    return size ? Buffer.from(out.subarray(0, size)) : null
  }
}

function writer(encode: (previous: Buffer, input: Buffer) => Buffer | null) {
  const opening = Buffer.alloc(0)
  const tips = new WeakMap<ArchiveBase['state'], Buffer>()
  return (record: { state: ArchiveBase['state'] }, previous?: ArchiveBase['state']) => {
    // The prior buffer captured this exact position at the time of writing.
    // A recovered or evicted parent supplies its own database state.
    const input = Buffer.from(JSON.stringify(record))
    const prior = previous && (tips.get(previous) ?? Buffer.from(JSON.stringify({ state: previous })))
    const row = encode(prior ?? opening, input)
    if (!row) return
    if (input.length <= 128 * 1024) tips.set(record.state, input)
    return row
  }
}

const encode = process.versions.bun && process.env.TRACE7_NATIVE_RECORD
  ? bunEncoder(process.env.TRACE7_NATIVE_RECORD) : nodeCodec?.encode
export const nativeRecord = encode && writer(encode)
