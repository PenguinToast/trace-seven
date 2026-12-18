/** E290, offline only. Run from game/ with Bun and explicit WORKLOAD.json paths.
 * Check whole-game and interleaved incremental TS against the original receipts.
 * Timings exclude IPC, GPU work, schedule validation and simulated actor delays. */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { parseArgs } from 'node:util'
import { auditor, incrementalAuditor, type Workload } from './audit.ts'

type Receipt = ReturnType<ReturnType<typeof auditor>>
type Cursor = (offset: number, choices: number[], complete: boolean) => Receipt | { deal: number; offset: number }
type Open = (deal: number) => Cursor
type Tape = { spec: Workload & { parallel: number; mode: string }; choices: number[][]; checked: Receipt[] }
type Packet = { tick: number; deal: number; offset: number; size: number; complete: boolean }
const sizes = [0, 64, 128]
const pin = createHash('sha256').update(readFileSync(new URL('./audit.ts', import.meta.url), 'utf8')
  .replaceAll('\r\n', '\n')).digest('hex')

function load(path: string) {
  const source = createHash('sha256')
  const read = (ext: string) => {
    const bytes = readFileSync(path.slice(0, -5) + ext + '.json')
    source.update(bytes).update('\0')
    return JSON.parse(bytes.toString('utf8'))
  }
  const tape: Tape = { spec: read(''), choices: read('.choices'), checked: [] }
  const report = read('.audit')
  tape.checked = report.checked
  const { spec, choices, checked } = tape
  assert(!('ordinals' in spec) && spec.mode === 'policy' && Number.isSafeInteger(spec.parallel) && spec.parallel > 0)
  assert.deepEqual([report.replayed, report.disputed], [[], []], 'Use an unrepaired original dispatch')
  assert(Array.isArray(choices) && choices.length === spec.games && checked.length === spec.games)
  for (const [id, line] of choices.entries()) {
    const row = checked[id]
    assert(row.deal === id && (row.winner === 'corp' || row.winner === 'runner') && /^[0-9a-f]{64}$/.test(row.digest))
    assert(Array.isArray(line) && line.length > 0 && line.length + row.passes === row.steps)
  }
  return { tape, hash: source.digest('hex') }
}

// One request per occupied slot per tick. A newly vacant slot is filled on
// the following tick in slot order. A terminal is known only after sending
// its last choice, so an exact multiple of size needs an empty final seal.
function dispatch({ spec, choices }: Tape, width: number) {
  const packets: Packet[] = []
  const slots = Array<number>(Math.min(spec.parallel, spec.games)).fill(0)
  for (const [deal, moves] of choices.entries()) {
    const start = Math.min(...slots)
    const slot = slots.indexOf(start)
    slots[slot] = start + moves.length
    let offset = 0
    while (width && offset + width <= moves.length) {
      packets.push({ tick: start + offset + width, deal, offset, size: width, complete: false })
      offset += width
    }
    packets.push({ tick: slots[slot], deal, offset, size: moves.length - offset, complete: true })
  }
  packets.sort((a, b) => a.tick - b.tick || Number(a.complete) - Number(b.complete) || a.deal - b.deal)
  return { packets, slots }
}

// Eligibility by actor work completed, not a wall-clock prediction. Use the
// whole tape here, even when timing only one referee's share of games.
function exposure({ slots, packets }: ReturnType<typeof dispatch>) {
  const rows = slots.reduce((a, b) => a + b)
  const at = [25, 50, 75, 90].map(percent => {
    let tick = 0
    while (slots.reduce((a, b) => a + Math.min(tick, b), 0) * 100 < percent * rows) tick++
    const eligible = packets.reduce((n, p) => n + (p.tick <= tick ? p.size : 0), 0)
    return { percent, tick, eligible }
  })
  return { rows, calls: Math.max(...slots), packets: packets.length, at }
}

function boundaries(open: Open, { choices, checked }: Tape) {
  assert.throws(() => open(-1), /Invalid audit deal/)
  assert.throws(() => open(choices.length), /Invalid audit deal/)
  const deal = choices.findIndex(c => c.length >= 4)
  assert(deal >= 0)
  const moves = choices[deal]
  const start = () => {
    const next = open(deal)
    assert.deepEqual(next(0, moves.slice(0, 2), false), { deal, offset: 2 })
    return next
  }
  for (const offset of [0, 1, 3, -1, 2.5]) {
    const next = start()
    assert.throws(() => next(offset, moves.slice(2), true), /Noncontiguous/)
    assert.throws(() => next(2, moves.slice(2), true), /Closed/)
  }
  assert.throws(() => start()(2, [], false), /Invalid chunk size/)
  assert.throws(() => start()(2, [], true), /Incomplete audit game/)
  assert.throws(() => start()(2, [-1], true), /Invalid audit choice/)
  const partial = start()
  assert.throws(() => partial(2, [moves[2], -1], false), /Invalid audit choice/)
  assert.throws(() => partial(3, moves.slice(3), true), /Closed/)
  assert.throws(() => start()(2, [...moves.slice(2), 0], true), /Extra choice/)
  const next = start()
  assert.deepEqual(next(2, moves.slice(2), false), { deal, offset: moves.length })
  assert.deepEqual(next(moves.length, [], true), checked[deal])
  assert.throws(() => next(moves.length, [], true), /Closed/)
}

function trial(tape: Tape, packets: Packet[], games: number, open: Open) {
  const live = new Map<number, Cursor>(), done = new Set<number>()
  let peakOpen = 0, rows = 0, steps = 0
  // A forced collection between arms only. Resident memory still includes
  // the runtime's high-water allocations from preceding arms.
  Reflect.get(globalThis, 'Bun').gc(true)
  const rss = () => process.memoryUsage.rss()
  const startBytes = rss()
  let peakBytes = startBytes
  const start = performance.now()
  for (const { deal, offset, size, complete } of packets) {
    assert(!done.has(deal))
    if (!live.has(deal)) live.set(deal, open(deal))
    peakOpen = Math.max(peakOpen, live.size)
    const moves = tape.choices[deal].slice(offset, offset + size)
    const reply = live.get(deal)!(offset, moves, complete)
    rows += size
    if (complete) {
      assert.equal(offset + size, tape.choices[deal].length)
      assert.deepEqual(reply, tape.checked[deal])
      steps += tape.checked[deal].steps
      done.add(deal)
      live.delete(deal)
    } else assert.deepEqual(reply, { deal, offset: offset + size })
    peakBytes = Math.max(peakBytes, rss())
    assert(peakBytes < 2 ** 31, 'Reached 2 GiB RSS')
  }
  const seconds = (performance.now() - start) / 1000
  assert(live.size === 0 && done.size === games)
  return { games, rows, steps, seconds, packets: packets.length, peakOpen, startBytes, peakBytes }
}

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  games: { type: 'string', default: '36' }, repeat: { type: 'string', default: '2' },
} })
const games = Number(values.games), repeat = Number(values.repeat)
if (!('bun' in process.versions) || !positionals.length || positionals.some(p => !p.endsWith('.json')) ||
    ![games, repeat].every(v => Number.isSafeInteger(v) && v > 0))
  throw Error('Expected Bun, --games N per workload, --repeat N and WORKLOAD.json paths')
for (const [round, path] of positionals.entries()) {
  const { tape, hash } = load(path)
  const { spec } = tape
  assert(games <= spec.games)
  const check = auditor(spec), cursor = incrementalAuditor(spec)
  const whole: Open = deal => (offset, choices, complete) => {
    assert(complete && !offset)
    return check({ deal, choices, complete })
  }
  if (!round) boundaries(cursor, tape)
  // Deterministic strata span all registrations, including refills.
  const ids = Array.from({ length: games }, (_, i) => {
    const first = Math.floor(i * spec.games / games)
    const span = Math.floor((i + 1) * spec.games / games) - first
    return first + createHash('sha256').update(spec.seed + ':' + i).digest().readUInt32LE() % span
  })
  const selected = new Set(ids)
  const plans = sizes.map(width => {
    const all = dispatch(tape, width)
    return { width, open: width ? cursor : whole, exposure: exposure(all),
      packets: all.packets.filter(p => selected.has(p.deal)) }
  })
  console.log(JSON.stringify({ path, hash, pin, seed: spec.seed, ids, exposure: plans.map(({ width, exposure }) => ({ width, ...exposure })) }))
  for (let i = -1; i < repeat; i++) {
    const warmup = i < 0, n = warmup ? Math.min(4, games) : games
    const warm = new Set(ids.slice(0, n))
    const order = round % sizes.length
    const rotated = [...plans.slice(order), ...plans.slice(0, order)]
    for (const { width, packets, open } of i % 2 ? rotated.reverse() : rotated) {
      const result = trial(tape, warmup ? packets.filter(p => warm.has(p.deal)) : packets, n, open)
      console.log(JSON.stringify({ path, width, trial: i, ...result }))
    }
  }
}
