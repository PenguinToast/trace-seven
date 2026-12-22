// From game/ after building the Rust workspace. No server or database required.
// cargo build --locked --release --manifest-path rust/Cargo.toml
// ./with-bun bun --no-env-file --no-install rust/parity.mjs [--expanded] [--debug]
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseArgs } from 'node:util'

const usage = `Run from game/ with ./with-bun bun --no-env-file --no-install rust/parity.mjs
  --reference  Path to an independent game/ checkout for the TypeScript run.
  --expanded   Add twelve fixed varied pairings to the four stock pairs.
  --debug      Use the debug build instead of release in rust/target or CARGO_TARGET_DIR.

Capture Hard AI decisions independently in TypeScript and with native libraries.
Replay the same signed trace in both implementations and compare every output
through the end of play or engineTiming's 500-decision cap. Full games include
both seats, omniscient and spectator views. Headless games use manual windows.`

const lanes = ['full', 'headless']
const script = fileURLToPath(import.meta.url)
const game = fileURLToPath(new URL('../', import.meta.url))

function libraries(debug) {
  const dir = resolve(process.env.CARGO_TARGET_DIR || join(game, 'rust/target'), debug ? 'debug' : 'release')
  const prefix = process.platform === 'win32' ? '' : 'lib'
  const suffix = process.platform === 'win32' ? 'dll' : process.platform === 'darwin' ? 'dylib' : 'so'
  const env = {}
  for (const name of ['engine', 'entropy', 'archive', 'record']) {
    const file = join(dir, prefix + 'trace7_' + name + '.' + suffix)
    if (!existsSync(file)) throw Error('Missing ' + file + '. Build the Rust workspace first.')
    env['TRACE7_NATIVE_' + name.toUpperCase()] = file
  }
  return env
}

// Check the loaded implementations in each process, including when an
// inherited environment had the reference run pointed at a native build.
async function verifyBindings(native) {
  const { Match } = await import('../engine.ts')
  const engine = await import('../engine/native.ts')
  const { nativeEntropy } = await import('../engine/nativeEntropy.ts')
  const { nativeRecord } = await import('../server/nativeRecord.ts')
  for (const [name, binding] of Object.entries({ ...engine, nativeEntropy, nativeRecord })) {
    if (!!binding !== native) throw Error('Unexpected implementation for ' + name)
  }

  // Visibility and archive recovery use the same library. Exercise a
  // real four-view opening and reject a silent reader fallback.
  const { decks } = await import('../catalog.ts')
  const { archiveStep } = await import('../server/boardStorage.ts')
  const { recoverBranch } = await import('../server/nativeArchive.ts')
  const match = new Match('parity', decks['starter-corp'], decks['starter-runner'], undefined, undefined, true)
  const { bytes } = archiveStep({ frame: match.frame(), menu: match.menu() }, { kind: 'opening' }, 0, undefined, match)
  if (!!recoverBranch([{ rev: 0, parent: -1, frame: bytes }]) !== native)
    throw Error('Unexpected archive reader or failed native recovery')
}

function run(implementation, bindings, mode, path, original) {
  const env = { ...process.env }
  for (const key in env) if (key.startsWith('TRACE7_NATIVE_')) delete env[key]
  // An independent checkout catches changes accidentally made in both the
  // compatibility path and its Rust replacement.
  const cwd = original ? resolve(original) : game
  const entry = original ? join(cwd, 'bench/engineTiming.mjs') : script
  const args = ['--no-env-file', '--no-install', entry, mode]
  if (path) args.push(path)
  const child = spawnSync(process.execPath, args, {
    cwd, env: { ...env, ...bindings, TRACE7_PARITY_CHILD: implementation },
    encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  })
  if (child.error) throw child.error
  if (child.status !== 0) throw Error(implementation + ' ' + mode + ' failed\n' + child.stderr.slice(-2000))
  return child.stdout.trim()
}

function compareChoices(reference, candidate, count) {
  if (reference.length !== count * lanes.length || candidate.length !== reference.length)
    throw Error('Unexpected game count')
  for (const [i, expected] of reference.entries()) {
    const actual = candidate[i]
    const name = expected.args.at(-1) + ' ' + expected.args[0]
    if (JSON.stringify(expected.args) !== JSON.stringify(actual.args)) throw Error('Deal changed for ' + name)
    const length = Math.max(expected.trace.length, actual.trace.length)
    for (let step = 0; step < length; step++) {
      if (!expected.trace[step] || expected.trace[step] !== actual.trace[step])
        throw Error('Choice mismatch for ' + name + ' at decision ' + (step + 1))
    }
    if (actual.winner !== expected.winner || (!expected.winner && length !== 500))
      throw Error('Unexpected outcome for ' + name)
  }
}

async function parity({ debug, expanded, reference: original }) {
  const bindings = libraries(debug)
  const dir = mkdtempSync(join(tmpdir(), 'trace7-parity-'))
  try {
    let pool
    if (expanded) {
      const { matchups } = await import('../bench/neural/decks.ts')
      const pairs = matchups('varied')
      pool = join(dir, 'expanded.json')
      writeFileSync(pool, JSON.stringify({ unlimited: [pairs.map(p => p[0]), pairs.map(p => p[1])] }))
    }
    const expected = JSON.parse(run('typescript', {}, 'capture', pool, original))
    const actual = JSON.parse(run('native', bindings, 'capture', pool))
    const count = expanded ? 16 : 4
    compareChoices(expected, actual, count)

    const trace = join(dir, 'moves.json')
    writeFileSync(trace, JSON.stringify(expected))
    const hashes = (name, env, root) => run(name, env, 'hash', trace, root).split('\n').map(line => JSON.parse(line))
    const reference = hashes('typescript', {}, original)
    const native = hashes('native', bindings)
    for (const lane of lanes) {
      const games = expected.filter(g => g.args.at(-1) === lane)
      const moves = games.reduce((n, g) => n + g.trace.length, 0)
      const a = reference.find(row => row.lane === lane), b = native.find(row => row.lane === lane)
      if (games.length !== count || !moves || a?.moves !== moves || b?.moves !== moves ||
          !/^[0-9a-f]{64}$/.test(a.hash) || a.hash !== b.hash) throw Error('Output mismatch for ' + lane)
      const choices = createHash('sha256').update(JSON.stringify(games.map(g => g.trace))).digest('hex')
      console.log(JSON.stringify({ lane, games: count, capped: games.filter(g => !g.winner).length, moves, choices, output: a.hash }))
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

if (process.env.TRACE7_PARITY_CHILD) {
  await verifyBindings(process.env.TRACE7_PARITY_CHILD === 'native')
  await import('../bench/engineTiming.mjs')
} else {
  const { values } = parseArgs({ options: {
    reference: { type: 'string' }, expanded: { type: 'boolean' }, debug: { type: 'boolean' }, help: { type: 'boolean', short: 'h' },
  } })
  if (values.help) console.log(usage)
  else if (!process.versions.bun) throw Error(usage)
  else await parity(values)
}
