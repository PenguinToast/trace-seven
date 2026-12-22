// Run from game/ with Bun. Build commands and scope are in MANUAL.md.
import { randomBytes, randomUUID } from 'node:crypto'
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { parseArgs } from 'node:util'

const { values } = parseArgs({ options: {
  pool: { type: 'string', default: 'supported' }, seed: { type: 'string', default: 'manual-parity' },
  start: { type: 'string', default: '0' }, games: { type: 'string' },
  debug: { type: 'boolean' }, verify: { type: 'string' },
} })
const { pool, seed } = values
if (!process.versions.bun || !['supported', 'starter', 'gateway', 'standard', 'varied'].includes(pool))
  throw Error('Run with Bun and --pool supported, starter, gateway, standard or varied')
const profile = values.debug ? 'debug' : 'release'
const windows = process.platform === 'win32'
const verifier = values.verify ? resolve(values.verify) : resolve(process.env.CARGO_TARGET_DIR || 'bench/rust/target',
  profile, windows ? 'trace7-sim.exe' : 'trace7-sim')
const entropy = resolve(process.env.CARGO_TARGET_DIR || 'rust/target', profile,
  windows ? 'trace7_entropy.dll' : 'libtrace7_entropy.' + (process.platform === 'darwin' ? 'dylib' : 'so'))
for (const file of [verifier, entropy]) if (!existsSync(file)) throw Error('Build first, missing ' + file)

// Keep the engine and oracle on the reference implementation. Only a second
// instance of the entropy binding loads native code to check the signed menus.
for (const key in process.env) if (key.startsWith('TRACE7_NATIVE_')) delete process.env[key]
const { Match } = await import('../engine.ts')
const { trace, randomChoice, gatewayPair } = await import('../bench/rust/oracle.ts')
const { matchups } = await import('../bench/neural/decks.ts')
process.env.TRACE7_NATIVE_ENTROPY = entropy
const { nativeEntropy } = await import('../engine/nativeEntropy.ts?manualParity')
delete process.env.TRACE7_NATIVE_ENTROPY
if (!nativeEntropy || (await import('../engine/nativeEntropy.ts')).nativeEntropy)
  throw Error('Expected independent TypeScript and Rust signers')

const gateway = Array.from({ length: 4 }, (_, i) => gatewayPair(i))
const fixed = pool === 'supported' ? [...matchups('starter'), ...gateway] : pool === 'gateway' ? gateway : undefined
const width = (fixed ?? matchups(pool)).length
const start = Number(values.start), games = Number(values.games ?? width)
if (![start, games, start + games].every(Number.isSafeInteger) || start < 0 || games < 1 || !seed)
  throw Error('Expected a nonempty seed, nonnegative start and positive game count')
const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
const terms = actions => JSON.stringify(actions.map(({ key, ...action }) => action))
let prompts = 0, offers = 0, decisions = 0
const lengths = []

function* signedGame(index) {
  const pair = (fixed ?? matchups(pool, Math.floor(index / width)))[index % width]
  const [corp, runner] = pair
  const deal = seed + '/' + index
  const game = new Match(deal, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing)
  const secret = randomBytes(32).toString('base64url')
  game.upgradeMenu(randomUUID(), index, secret)
  let step = 0
  function fail(what) {
    throw Error(what + ' mismatch at deal ' + index + ', step ' + step)
  }
  function choose(view) {
    const seat = game.actingSeat
    const full = game.project(seat)
    if (view.side !== seat || view.phase !== full.phase || view.window !== full.window ||
        terms(view.actions) !== terms(full.actions)) fail('Full and headless menu')
    const pick = randomChoice(deal, step, view.actions)
    // The private decision contains the original copy identities and prices.
    // Neither those terms nor the match credential enter the simulator pipe.
    const keys = nativeEntropy.offer(secret, game.wire, game.generation, game.current)
    if (keys.length !== full.actions.length || full.actions.some((a, i) => keys[i] !== a.key)) fail('Signature')
    const key = full.actions[pick].key
    if (nativeEntropy.select(secret, game.wire, game.generation, game.current, [key])?.[0] !== pick)
      fail('Selected index')
    if (!step && nativeEntropy.select(secret, game.wire, game.generation, game.current, [view.actions[pick].key]))
      fail('Out-of-scope key rejection')
    game.apply(seat, key)
    offers += keys.length
    if (keys.length > 1) decisions++
    prompts++
    step++
    return pick
  }
  for (const row of trace(pair, { index, seed, mode: 'policy', limit: 6000 }, choose)) {
    if (row.type === 'end') {
      if (row.step !== step || (game.winner ?? null) !== row.winner || (game.reason ?? null) !== row.reason ||
          (game.winCondition ?? null) !== row.winCondition || game.randomIndex !== row.state.randomIndex) fail('Terminal')
      lengths.push(step)
    }
    yield JSON.stringify(row) + '\n'
  }
}

// Keep hidden piles and chance tapes in a bounded pipe. The verifier reports
// field names and examples of mismatches. Only publish counts and locations.
const proc = Bun.spawn([verifier, 'verify', '-'], { stdin: 'pipe', stdout: 'pipe', stderr: 'ignore' })
const output = new Response(proc.stdout).text()
try {
  let bytes = 0
  for (let index = start; index < start + games; index++) {
    for (const line of signedGame(index)) {
      bytes += proc.stdin.write(line)
      if (bytes >= 65536) {
        await proc.stdin.flush()
        bytes = 0
      }
    }
  }
} finally {
  await proc.stdin.end()
}
const status = await proc.exited
if (status !== 0 && status !== 1) throw Error('Verifier exited with status ' + status)
const report = JSON.parse(await output)
if (report.games !== games || lengths.length !== games || prompts !== report.steps)
  throw Error('Incomplete verifier output')
const { complete, prefixSteps, checkedMenus, checkedStates, checkedSamples, mismatched, unsupported, truncated } = report
const passed = report.passed && status === 0 && complete === games && prefixSteps === prompts &&
  checkedMenus === prompts && checkedStates === prompts + games
lengths.sort((a, b) => a - b)
const median = (lengths[(games - 1) >> 1] + lengths[games >> 1]) / 2
console.log(JSON.stringify({
  pool, start, games, passed, complete, prompts, decisions, offers, prefixSteps, checkedMenus, checkedStates, checkedSamples,
  shortest: lengths[0], median, longest: lengths.at(-1), mismatched, unsupported, truncated,
  failures: report.ruleFailures.map(({ game, step, field }) => ({ index: start + game, step, field })),
  stops: report.stops.map(({ seed, step, reason }) => ({ index: Number(seed.split('/').at(-1)), step, reason })),
}))
if (!passed) process.exitCode = 1
