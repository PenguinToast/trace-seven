/** E1291. Follow a prior action only when its original key remains unique.
 * A changed or unavailable move is evidence, never a new policy target. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import type { Deck } from '../../../catalog.ts'
import { openEngine, replay } from './catalog_oracle.ts'
import { registration } from './expanded_catalog.ts'

type Engine = Awaited<ReturnType<typeof openEngine>>
type Entry = { seed: string, corp: Deck, runner: Deck }
type Tape = { pairs: Entry[], choices: number[][], ends: { steps: number, passes: number, winner: string, digest: string, deal: number }[] }

function match(engine: Engine, row: Entry) {
  const { seed, corp, runner } = structuredClone(row)
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  return new engine.Match(seed, corp, runner, undefined, undefined, false, corp.format, timing, 'headless')
}

export function align(keys: string[], old: string[], index: number) {
  assert.ok(Number.isSafeInteger(index) && index >= 0 && index < old.length)
  const selected = old[index]
  assert.equal(old.indexOf(selected), old.lastIndexOf(selected))
  const i = keys.indexOf(selected)
  assert.equal(i, keys.lastIndexOf(selected))
  return i
}

function transfer(before: Engine, after: Engine, data: Tape, deal: number) {
  const entry = data.pairs[deal], tape = data.choices[deal]
  const a = match(before, entry), b = match(after, entry)
  const changes = [], choices: number[] = []
  let steps = 0, used = 0
  while (!a.winner || !b.winner) {
    if (a.winner || b.winner || a.actingSeat !== b.actingSeat) {
      return { deal, changes, stop: 'different turn or terminal', steps }
    }
    const side = a.actingSeat, x = a.project(side).actions, y = b.project(side).actions
    const old = x.map(v => v.key), now = y.map(v => v.key)
    const pass = x.length === 1 && x[0].kind === 'continue'
    const i = pass ? 0 : tape[used++]
    const j = align(now, old, i)
    if (old.length !== now.length || old.some((k, p) => k !== now[p])) {
      const describe = (v: typeof x[number]) => [v.kind, v.id ?? null]
      changes.push({ steps, side, i, j, old: old.length, now: now.length,
        added: y.filter(v => !old.includes(v.key)).map(describe),
        removed: x.filter(v => !now.includes(v.key)).map(describe) })
    }
    if (j < 0) return { deal, changes, stop: 'missing selected key', steps }
    if (y.length !== 1 || y[0].kind !== 'continue') choices.push(j)
    a.apply(side, old[i])
    b.apply(side, now[j])
    steps++
  }
  assert.equal(steps, data.ends[deal].steps)
  assert.equal(used, tape.length)
  assert.equal(a.winner, data.ends[deal].winner)
  return { deal, changes, steps, choices, winner: b.winner }
}

async function check(engine: Engine, entries: Entry[], actions: number[][]) {
  const pairs = entries.map(row => {
    const p = registration(row, engine.catalog, engine.lists, engine.ext.map)
    assert.deepEqual(JSON.parse(JSON.stringify(p)), row)
    return [p.corp, p.runner] as [Deck, Deck]
  })
  const { checked } = await replay(engine, pairs, {
    seeds: entries.map(p => p.seed),
    start: i => {
      let j = 0
      return {
        choose: () => actions[i][j],
        observe(_game, v, selected) {
          if (v.actions.length !== 1 || v.actions[0].kind !== 'continue') {
            assert.equal(selected, actions[i][j++])
          }
        },
        finish() { assert.equal(j, actions[i].length) }
      }
    }
  })
  return checked
}

if (import.meta.main) {
  const [base, current, tape] = process.argv.slice(2)
  const data: Tape = JSON.parse(readFileSync(tape, 'utf8'))
  const before = await openEngine(base), after = await openEngine(current)
  assert.equal(data.pairs.length, 102)
  assert.deepEqual(await check(before, data.pairs, data.choices), data.ends)
  const comparisons = data.pairs.map((_, i) => transfer(before, after, data, i))
  const matched = comparisons.filter(x => x.choices !== undefined)
  const checked = await check(after, matched.map(x => data.pairs[x.deal]), matched.map(x => x.choices!))
  const same = [], changed = []
  for (const [i, x] of matched.entries()) {
    const end = checked[i], old = data.ends[x.deal]
    assert.equal(end.steps, x.steps)
    assert.equal(end.winner, x.winner)
    if (end.digest === old.digest) same.push(x.deal)
    else changed.push(x.deal)
  }
  const differences = comparisons.filter(x => x.changes.length || x.stop)
    .map(({ choices, ...value }) => value)
  console.log(JSON.stringify({ same, changed, differences, games: matched.length,
    steps: checked.reduce((n,x) => n + x.steps, 0),
    winsChanged: matched.filter((x, i) => checked[i].winner !== data.ends[x.deal].winner).map(x => x.deal) }))
}
