/** E1507. Audit an unfinished game exactly up to the recorded step limit.
 * Do not let a technical limit manufacture a terminal result.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import type { Side } from '../../../types.ts'
import { openEngine } from './catalog_oracle.ts'
import { encoder, profile, checkFrame, registration, visibleInstalls } from './expanded_catalog.ts'
import { checkVisible } from './catalog_preflight.ts'
import { discovery } from './turn_discovery.ts'

const [dir, src, ...extra] = process.argv.slice(2)
assert.ok(dir && src && !extra.length)
const { catalog, lists, Match, ext } = await openEngine(dir)
const { RunHistory, auditPacker, policyObservation, words, POLICY_LIMIT } = await encoder(ext)
const { pair, choices, end } = JSON.parse(readFileSync(src, 'utf8'))
assert.equal(end.steps, POLICY_LIMIT)
assert.equal(end.winner, null)
assert.ok(Array.isArray(choices) && choices.length + end.passes === end.steps)
const verified = registration(pair, catalog, lists, ext.map)
assert.deepEqual(JSON.parse(JSON.stringify(verified)), pair)
const { corp, runner, seed } = verified
const events = new Set(Object.values(catalog.cards).filter(c => c.type === 'event').map(c => c.id))

function prefix(full: boolean) {
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const g = new Match(seed, corp, runner, undefined, undefined, false, corp.format,
    timing, full ? 'full' : 'headless')
  const history = new RunHistory(), previous: Partial<Record<Side, number[]>> = {}
  const pack = { corp: auditPacker(runner.cards, profile, history), runner: auditPacker(corp.cards, profile, history) }
  const digest = createHash('sha256'), word = Buffer.allocUnsafe(4)
  const monitor = discovery(events)
  const menus = new Map<string, number>()
  let cursor = 0, passes = 0
  for (let step = 0; step < POLICY_LIMIT; step++) {
    assert.ok(!g.winner)
    const side = g.actingSeat, v = visibleInstalls(g.project(side))
    if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
      passes++
      monitor.observe(v, 0)
      g.apply(side, v.actions[0].key)
      continue
    }
    checkVisible(v, ext.map)
    const move = choices[cursor++]
    assert.ok(Number.isSafeInteger(move) && move >= 0 && move < v.actions.length)
    monitor.observe(v, move)
    const key = [side, v.turn, v.phase, v.focus?.id, ...new Set(v.actions.map(a => a.kind))].join('/')
    menus.set(key, 1 + (menus.get(key) ?? 0))
    let packed: Int16Array
    if (full) {
      const result = pack[side](v, previous[side], move)
      packed = result.packed
      previous[side] = result.selected
    } else {
      const opponent = side === 'corp' ? runner : corp
      const row = policyObservation(v, opponent.cards, previous[side], profile, history)
      packed = words(row)
      previous[side] = (row.historyActions ?? row.actions)[move]
    }
    checkFrame(packed, side, v.actions.length)
    const buf = Buffer.from(packed.buffer, packed.byteOffset, packed.byteLength)
    word.writeUInt32LE(buf.length)
    digest.update(word)
    digest.update(endianness() === 'BE' ? buf.swap16() : buf)
    word.writeUInt32LE(move)
    digest.update(word)
    g.apply(side, v.actions[move].key)
  }
  assert.ok(!g.winner)
  assert.equal(cursor, choices.length)
  assert.equal(passes, end.passes)
  assert.equal(digest.digest('hex'), end.digest)
  return { turns: monitor.turns, frequent: [...menus].sort((a, b) => b[1] - a[1]).slice(0, 6) }
}

const checked = prefix(false)
assert.deepEqual(prefix(true), checked)
console.log(JSON.stringify(checked))
