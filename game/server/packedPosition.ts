// Share one archive handle between single-row reads and branch cursors.
// This module must stay independent of boardStorage and its validators.
import { createRequire } from 'node:module'
import { nodeCodec } from './nodeCodec.ts'

export type Library = {
  symbols: {
    trace7_archive_unpack(input: Uint8Array, length: number, output: Buffer, capacity: number): number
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
    trace7_archive_unpack: { args: ['buffer', 'u32', 'buffer', 'u32'], returns: 'u32' },
    trace7_archive_open: { args: ['u8'], returns: 'ptr' },
    trace7_archive_read: { args: ['ptr', 'buffer', 'u32', 'u8'], returns: 'i32' },
    trace7_archive_response: { args: ['ptr'], returns: 'ptr' },
    trace7_archive_close: { args: ['ptr'], returns: 'void' },
  })
  return { symbols, toBuffer }
}

export const archiveLibrary = process.versions.bun && process.env.TRACE7_NATIVE_ARCHIVE
  ? load(process.env.TRACE7_NATIVE_ARCHIVE) : undefined
const maxBytes = 8 * 1024 * 1024
let scratch: Buffer | undefined

// The native reader owns the binary formats. Parse its ordered JSON
// synchronously so the next call can immediately reuse the output buffer.
export function unpackPosition(bytes: Uint8Array): unknown {
  if (!bytes.length || bytes.length > maxBytes) throw Error('Invalid packed position')
  if (nodeCodec) {
    const raw = nodeCodec.unpack(Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes))
    if (!raw) throw Error('Invalid packed position')
    return JSON.parse(raw)
  }
  if (!archiveLibrary) throw Error('Native archive reader unavailable')
  const output = scratch ??= Buffer.allocUnsafe(maxBytes)
  const size = archiveLibrary.symbols.trace7_archive_unpack(bytes, bytes.length, output, output.length)
  if (!size || size > output.length) throw Error('Invalid packed position')
  return JSON.parse(output.toString('utf8', 0, size))
}
