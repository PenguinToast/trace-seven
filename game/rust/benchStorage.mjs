// From game/ run ./with-bun ./postgres run node --experimental-strip-types rust/benchStorage.mjs DIR [rounds]
// DIR contains v3.bin and one or more *.bin alternatives. Each is the same
// ordered set of branches framed as in trace7-live. No match or codec work
// is timed. The logged disposable table includes PostgreSQL WAL commit cost.
import { createHash, randomUUID } from 'node:crypto'
import { lstatSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import pg from 'pg'
import { branchFrames } from '../server/archiveBranch.ts'

const [, , dir, count = '3'] = process.argv
const rounds = Number(count)
if (!dir || process.argv.length > 4 || !Number.isInteger(rounds) || rounds < 1 || rounds > 20)
  throw Error('Usage: rust/benchStorage.mjs DIR [rounds from 1 to 20]')

// ./postgres also accepts arbitrary DATABASE_URL values. Never connect to
// those, even if they point at localhost (which could be a forwarded port).
const socket = fileURLToPath(new URL('../.postgres', import.meta.url))
const local = 'postgresql://nr_game@localhost:55431/netrunner?host=' + Buffer.from(socket).toString('hex').replace(/../g, '%$&')
if (process.versions.bun || process.env.DATABASE_URL !== local || !lstatSync(socket).isDirectory())
  throw Error('Use ./with-bun ./postgres run node with DATABASE_URL unset. Only this checkout’s private PostgreSQL socket is supported.')

const MiB = 1024 * 1024
const names = readdirSync(dir).filter(name => name.endsWith('.bin')).sort()
if (names.length < 2 || !names.includes('v3.bin')) throw Error('Expected v3.bin and at least one alternative .bin file')
names.splice(names.indexOf('v3.bin'), 1)
names.unshift('v3.bin')
let bytesLeft = 512 * MiB
let appendsLeft = 500_000

function parse(name, reference) {
  const filename = join(dir, name)
  const info = lstatSync(filename)
  if (!info.isFile() || (bytesLeft -= info.size) < 0) throw Error('Expected regular files totaling at most 512 MiB')
  const data = readFileSync(filename)
  const branches = []
  let positions = 0, frameBytes = 0
  for (let offset = 0; offset < data.length;) {
    if (data.length - offset < 12) throw Error(name + ' has a truncated header at byte ' + offset)
    const rev = data.readInt32LE(offset), parent = data.readInt32LE(offset + 4), size = data.readUInt32LE(offset + 8)
    offset += 12
    if (size < 3 || size > 8 * MiB || size > data.length - offset)
      throw Error(name + ' has an invalid or incomplete frame at byte ' + offset)
    if (parent === -1) {
      // Same opaque 24-character keys and index insertion order across all variants.
      const id = createHash('sha256').update('storage-' + branches.length).digest('base64url').slice(0, 24)
      branches.push({ id, rows: [] })
    }
    const branch = branches.at(-1)
    if (!branch || (parent === -1 ? rev !== 0 : parent !== branch.rows.at(-1)?.rev || rev <= parent))
      throw Error(name + ' has a broken parent chain at position ' + positions)
    if (reference) {
      const expected = reference.branches[branches.length - 1]?.rows[branch.rows.length]
      if (expected?.rev !== rev || expected.parent !== parent)
        throw Error(name + ' differs from v3 at position ' + positions)
    }
    if ((appendsLeft -= rounds) < 0) throw Error('Reduce rounds or input size to at most 500,000 total append transactions')
    branch.rows.push({ rev, parent, frame: data.subarray(offset, offset + size) })
    frameBytes += size
    offset += size
    positions++
  }
  if (!positions || reference && reference.positions !== positions) throw Error(name + ' has missing positions')
  return {
    name, branches, positions, frameBytes, sha256: createHash('sha256').update(data).digest('hex'),
    append: [], read: [], storage: [],
  }
}

const variants = []
for (const name of names) variants.push(parse(name, variants[0]))
const schema = 'nr_test_storage_' + randomUUID().replaceAll('-', '')
const db = new pg.Client({
  host: socket, port: 55431, user: 'nr_game', database: 'netrunner', ssl: false,
  application_name: 'trace7-storage-benchmark', connectionTimeoutMillis: 5000,
  options: `-csearch_path=pg_catalog,${schema} -csynchronous_commit=on -clock_timeout=3s -cstatement_timeout=30s -cidle_in_transaction_session_timeout=30s`,
})

let interrupted = false
for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => { interrupted = true })
function checkRunning() {
  if (interrupted) throw Error('Storage benchmark interrupted')
}

async function append(id, step) {
  checkRunning()
  const start = performance.now()
  await db.query('BEGIN')
  await db.query('INSERT INTO steps(id,rev,parent,frame) VALUES ($1,$2,$3,$4)', [id, step.rev, step.parent, step.frame])
  await db.query('COMMIT')
  return performance.now() - start
}

// Follow visitBranch's 64-row batches and repeatable-read snapshot.
// Exclude byte comparisons from timing, including for large TOAST values.
async function readBranch({ id, rows }) {
  checkRunning()
  const start = performance.now()
  let verification = 0
  await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
  for (let i = 0; i < rows.length; i += 64) {
    const links = rows.slice(i, i + 64)
    const frames = await branchFrames(db, id, links)
    const check = performance.now()
    for (const [j, row] of frames.entries()) {
      if (!row.frame.equals(links[j].frame)) throw Error('Stored bytes differ at revision ' + row.rev)
    }
    verification += performance.now() - check
  }
  await db.query('COMMIT')
  return performance.now() - start - verification
}

async function measure(variant) {
  await db.query('TRUNCATE steps')
  for (const { id, rows } of variant.branches)
    for (const step of rows) variant.append.push(await append(id, step))
  await db.query('ANALYZE steps')
  const { rows: [size] } = await db.query(`
    SELECT pg_total_relation_size(oid) AS total,
           pg_indexes_size(oid) AS indexes,
           pg_total_relation_size(reltoastrelid) AS toast
    FROM pg_class WHERE oid = 'steps'::regclass`)
  // TOAST includes its own index. The remainder includes heap and maps.
  const total = Number(size.total), indexes = Number(size.indexes), toast = Number(size.toast)
  variant.storage.push({ total, toast, indexes, heapAndMaps: total - indexes - toast })
  for (const branch of variant.branches) variant.read.push(await readBranch(branch))
}

function timing(samples) {
  samples.sort((a, b) => a - b)
  const n = samples.length
  const median = (samples[Math.floor((n - 1) / 2)] + samples[Math.floor(n / 2)]) / 2
  return { n, median: +median.toFixed(3), p95: +samples[Math.ceil(n * .95) - 1].toFixed(3) }
}

async function run() {
  const { rows: [server] } = await db.query(`
    SELECT current_setting('server_version') AS version, current_setting('block_size') AS "blockBytes",
      current_setting('fsync') AS fsync, current_setting('synchronous_commit') AS "synchronousCommit",
      current_setting('default_toast_compression', true) AS "toastCompression"
    WHERE inet_server_addr() IS NULL AND current_database()='netrunner' AND current_user='nr_game'
      AND NOT pg_is_in_recovery() AND current_setting('port')='55431'`)
  if (!server) throw Error('Expected a local private netrunner database')
  await db.query('CREATE SCHEMA ' + schema)
  try {
    // Same layout as originalGameSchema + reportPathSchema in server/schema.ts.
    // The trace has no side, key or report flag. Those columns remain NULL.
    await db.query(`CREATE TABLE ${schema}.steps (
      id text, rev integer, parent integer NOT NULL, side text, key text, frame bytea NOT NULL,
      reported boolean, PRIMARY KEY(id,rev)
    )`)
    const first = variants[0].branches[0]
    await append(first.id, first.rows[0])
    await readBranch({ id: first.id, rows: first.rows.slice(0, 1) })
    for (let round = 0; round < rounds; round++) {
      // Rotate the starting format to share first-run and cache effects.
      for (let i = 0; i < variants.length; i++) await measure(variants[(i + round) % variants.length])
    }
    checkRunning()
    return {
      node: process.version, server, rounds, positions: variants[0].positions,
      branchLengths: variants[0].branches.map(b => b.rows.length),
      variants: variants.map(({ name, sha256, frameBytes, append, read, storage }) => ({
        name, sha256, frameBytes, storageBytesPerRound: storage,
        appendTransactionMs: timing(append), branchReadMs: timing(read),
      })),
    }
  } finally {
    // Never use CASCADE or look for schemas left by other sessions.
    await db.query('ROLLBACK')
    await db.query('DROP TABLE IF EXISTS ' + schema + '.steps')
    await db.query('DROP SCHEMA ' + schema)
  }
}

await db.connect()
try {
  console.log(JSON.stringify(await run()))
} finally {
  await db.end()
}
