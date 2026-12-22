// From game/ run ./with-bun bun --no-env-file --no-install rust/checkStorage.mjs DIRECTORY
// Read the framed streams from captureStorage.mjs and the alternative writers
// through the release archive library. No database or live saves required.
import { deepStrictEqual, throws } from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, lstatSync, readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const [, , dir] = process.argv
if (!process.versions.bun) throw Error('Run rust/checkStorage.mjs with Bun')
if (!dir || process.argv.length !== 3) throw Error('Expected a storage capture directory')
const names = readdirSync(dir).filter(name => name.endsWith('.bin') && name !== 'v3.bin').sort()
if (!names.length) throw Error('Expected at least one alternative .bin file alongside v3.bin')

for (const key of Object.keys(process.env)) if (key.startsWith('TRACE7_NATIVE_')) delete process.env[key]
const target = process.env.CARGO_TARGET_DIR || fileURLToPath(new URL('./target/', import.meta.url))
const library = process.platform === 'win32' ? 'trace7_archive.dll'
  : process.platform === 'darwin' ? 'libtrace7_archive.dylib' : 'libtrace7_archive.so'
const archive = resolve(target, 'release', library)
if (!existsSync(archive)) throw Error('Build the release archive library first. Missing ' + archive)
// Native libraries see the environment at process launch, before Bun's
// process.env changes. Configure the worker once in a fresh process.
if (process.env.TRACE7_CHECK_STORAGE_CHILD !== '1') {
  delete process.env.TRACE7_STORAGE_FORMAT
  delete process.env.TRACE7_TEST_RECORD_CODEC
  const child = spawnSync(process.execPath, ['--no-env-file', '--no-install', process.argv[1], dir], {
    env: { ...process.env, TRACE7_CHECK_STORAGE_CHILD: '1', TRACE7_NATIVE_ARCHIVE: archive,
      TRACE7_WORKER: '1' }, stdio: 'inherit',
  })
  if (child.error) throw child.error
  process.exit(child.status ?? 1)
}
process.env.TRACE7_NATIVE_ARCHIVE = archive
process.env.TRACE7_NATIVE_RECORD = archive.replace('trace7_archive.', 'trace7_record.')
const { encodePosition, expandArchive, playbackCompactor, readStored, verifyPosition } = await import('../server/boardStorage.ts')
const compact = playbackCompactor()

function* frames(name) {
  const path = join(dir, name)
  if (!lstatSync(path).isFile()) throw Error(name + ' must be a regular file')
  const data = readFileSync(path)
  for (let offset = 0; offset < data.length;) {
    if (data.length - offset < 12) throw Error(name + ' has a partial header at byte ' + offset)
    const rev = data.readInt32LE(offset), parent = data.readInt32LE(offset + 4), size = data.readUInt32LE(offset + 8)
    offset += 12
    if (size < 3 || size > data.length - offset) throw Error(name + ' has an invalid frame at byte ' + offset)
    const frame = data.subarray(offset, offset + size)
    yield { rev, parent, frame }
    offset += size
  }
}

function restore(saved, rev, previous) {
  const base = expandArchive(saved, rev, rev === 0 ? undefined : previous)
  // expandArchive normally defers checksum verification until the caller
  // projects a seat. Here every intermediate state must pass too.
  verifyPosition(base, saved)
  return base
}

// A later writer may attach optional envelope hints, or add logical state
// that older readers can relay without interpreting. Compaction must keep both.
function checkExtensions() {
  const header = { formatVersion: 3, playback: { kind: 'opening' }, reversible: false }
  const future = { nested: [1, '雪', false] }
  const state = { facts: { board: {}, audience: 3 }, future }
  const saved = readStored(encodePosition(header, 0, state))
  const hint = { opaque: ['extension'] }
  const { bytes } = playbackCompactor()({ ...saved, hint }, 0)
  if (bytes[2] !== 4) throw Error('Compaction discarded the default binary format')
  const newer = readStored(bytes)
  deepStrictEqual(newer.hint, hint)
  deepStrictEqual(newer.hash, saved.hash)
  deepStrictEqual(restore(newer, 0).state, state)
  throws(() => restore({ ...newer, delta: [{ ...state, future: null }] }, 0))
  throws(() => encodePosition({ ...header, requires: ['unsupported'] }, 0, state))
}
checkExtensions()

// Exercise each binary decoder once without compression and once with zlib,
// even when multiple compression settings produce the same envelope.
const probed = new Set()
function checkBoundary(frame) {
  const compression = ['raw', 'zlib'][frame[3]]
  if (!compression) throw Error('Unknown binary compression')
  const key = 'v' + frame[2] + '/' + compression
  if (probed.has(key)) return
  throws(() => readStored(frame.subarray(0, -1)), Error, key + ' accepted a truncated frame')
  throws(() => readStored(Buffer.concat([frame, Buffer.of(0)])), Error, key + ' accepted trailing data')
  probed.add(key)
}

const variants = names.map(name => ({
  name, rows: frames(name), mixed: [], packed: 0, native: 0,
  version: name.startsWith('packed') ? 4 : name.startsWith('native') ? 5 : undefined,
}))
let reference, full, retained, games = 0, positions = 0, step = 0
for (const { rev, parent, frame } of frames('v3.bin')) {
  if (frame[2] !== 3) throw Error('Expected a v3 reference at position ' + positions)
  if (rev === 0) {
    games++
    step = 0
  }
  if (rev === 0 ? parent !== -1 : parent !== reference?.rev || rev <= parent)
    throw Error('Broken reference chain at position ' + positions)
  const expected = readStored(frame)
  reference = restore(expected, rev, reference)
  let compactInput = expected
  for (const variant of variants) {
    const where = variant.name + ' game ' + games + ' revision ' + rev
    const row = variant.rows.next().value
    if (row?.rev !== rev || row.parent !== parent) throw Error('Missing or mismatched frame in ' + where)
    const version = row.frame[2]
    if (variant.version && version !== variant.version) throw Error('Expected v' + variant.version + ' in ' + where)
    const actual = readStored(row.frame)
    deepStrictEqual(actual, expected, 'Header, hash or delta differs in ' + where)
    if (version === 4) variant.packed++
    if (version === 5) variant.native++
    if (version === 4 && step % 3 === 1 || version === 5 && step % 3 === 2) compactInput = actual
    if (version === 4 || version === 5) checkBoundary(row.frame)

    // Start one branch on each encoding, then alternate. This exercises both
    // directions of handoff and every candidate row, including the opening.
    for (const lane of [0, 1]) {
      const saved = step % 2 === lane ? actual : expected
      const next = restore(saved, rev, variant.mixed[lane])
      deepStrictEqual(next.state, reference.state, 'Mixed state differs in ' + where + ' lane ' + lane)
      variant.mixed[lane] = next
    }
  }
  // Once the reopen window closes, the worker must still be able to
  // reconstruct the game while removing the private engine and offer.
  const { base, bytes } = compact(compactInput, rev, rev === 0 ? undefined : full)
  full = base
  if (bytes[2] !== 4 || bytes[3] !== 1) throw Error('Compaction fell back at revision ' + rev)
  const saved = readStored(bytes)
  retained = restore(saved, rev, retained)
  if (retained.state.engine || saved.offer) throw Error('Compaction retained a live credential or engine')
  deepStrictEqual(retained.state.facts, reference.state.facts, 'Compaction changed the recorded facts')
  positions++
  step++
}
if (!positions) throw Error('Empty v3 reference')
for (const { name, rows, packed, native } of variants) {
  if (!rows.next().done) throw Error('Unexpected extra frame in ' + name)
  console.log(JSON.stringify({ name, games, positions, packed, native, mixedChecksums: positions * 2 }))
}
