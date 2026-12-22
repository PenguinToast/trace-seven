// The listener pins this addon's path to its own Cargo build. Opening it
// synchronously also gates readiness of the archive and compaction threads.
type Codec = {
  encode(previous: Buffer, input: Buffer): Buffer | null
  unpack(input: Buffer): string | null
}

function load(path: string) {
  // Cargo emits .so, .dylib or .dll so require() cannot infer a Node addon.
  const library = { exports: {} as Codec }
  process.dlopen(library, path)
  const codec = library.exports
  if (typeof codec.encode !== 'function' || typeof codec.unpack !== 'function')
    throw Error('Incompatible archive codec')
  return codec
}

export const nodeCodec = !process.versions.bun && process.env.TRACE7_NODE_CODEC
  ? load(process.env.TRACE7_NODE_CODEC) : undefined
