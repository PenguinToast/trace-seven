/** A real Match counterpart to the Rust Physarum / two Jeitinho regression.
 * Run trigger_ready.py from game/ to check the two pinned TypeScript trees.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Puzzle } from '../../../puzzles/types.ts'
import type { Action } from '../../../types.ts'
import { openEngine } from './catalog_oracle.ts'
import { checkVisible } from './catalog_preflight.ts'
import { checkFrame, encoder, profile } from './expanded_catalog.ts'

async function compareRoot(root: string) {
  const { Match, ext } = await openEngine(root)
  const { puzzleDecks }: typeof import('../../../puzzles/setup.ts') =
    await import(pathToFileURL(resolve(root, 'puzzles/setup.ts')).href)
  const { RunHistory, policyObservation, words } = await encoder(ext)

  function trace(spare: number, clicks: number, first: number, declineFirst: boolean, mode: 'full' | 'headless') {
    // Puzzle setup overrides constructor timing. Keep the manual order picker
    // even when paying Physarum for Funhouse's one sub leaves no credits.
    const puzzle: Puzzle = {
      id: 'trigger-ready', title: 'Bypass', side: 'runner', difficulty: 1,
      art: 'physarum_entangler', hints: ['', ''], insight: '', target: { kind: 'steal' },
      timing: { corp: { manualWindows: true }, runner: { manualWindows: true } },
      clicks, corp: { identity: 'the_syndicate_profit_over_principle', credits: 0 },
      runner: {
        identity: 'the_catalyst_convention_breaker', credits: 1 + spare,
        scored: ['send_a_message'], discard: ['jeitinho', 'sure_gamble', 'jeitinho'],
      },
      servers: [{ id: 'hq', ice: [{ id: 'funhouse', rezzed: true, hosted: ['physarum_entangler'] }] }],
    }
    const decks = puzzleDecks(puzzle)
    const g = new Match('trigger-ready', decks.corp, decks.runner, undefined, puzzle, false, undefined, undefined, mode)
    const history = new RunHistory()
    const digest = createHash('sha256')
    let previous: number[] | undefined
    let frames = 0, passes = 0

    // Mirror the actor's forced-Continue shortcut. Hash every ordered menu,
    // including forced passes and the unplayed movement decision.
    function next() {
      for (;;) {
        const side = g.actingSeat
        assert.ok(g.manualTiming(side))
        const v = g.project(side)
        checkVisible(v, ext.map)
        digest.update(JSON.stringify([side, v.actions.map(a => a.key)]))
        if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
          assert.ok(++passes <= 32)
          g.apply(side, v.actions[0].key)
          continue
        }
        assert.equal(side, 'runner')
        const row = policyObservation(v, decks.corp.cards, previous, profile, history)
        const packed = words(row)
        checkFrame(packed, side, v.actions.length)
        digest.update(packed)
        frames++
        function choose(match: (action: Action) => boolean) {
          const index = v.actions.findIndex(match)
          assert.ok(index >= 0 && v.actions.filter(match).length === 1)
          previous = (row.historyActions ?? row.actions)[index]
          digest.update(JSON.stringify(index))
          g.apply(side, v.actions[index].key)
        }
        return { v, choose }
      }
    }

    const start = next()
    const heap = start.v.runner.discard.map(p => p.uid)
    assert.equal(g.runner.points, 3)
    start.choose(a => a.kind === 'run' && a.server === 'hq')
    const bypass = next()
    assert.equal(bypass.v.focus?.id, 'physarum_entangler')
    assert.deepEqual(bypass.v.actions.map(a => a.answer), [true, false])
    bypass.choose(a => a.answer === true)
    const order = next()
    assert.equal(g.runner.credits, spare)
    assert.deepEqual(order.v.actions.map(a => [a.trigger, a.pickPurpose, a.id, a.card]),
      [0, 2].map(i => ['bypass', 'order', 'jeitinho', heap[i]]))
    order.choose(a => a.card === heap[first])

    let paid = 0, installed: string | undefined
    for (const slot of [first, 2 - first]) {
      if (paid >= spare || paid >= clicks - 1) break
      const offer = next()
      assert.equal(offer.v.focus?.uid, heap[slot])
      assert.deepEqual(offer.v.actions.map(a => a.answer), [true, false])
      const accept = slot !== first || !declineFirst
      offer.choose(a => a.answer === accept)
      if (accept) {
        installed = heap[slot]
        paid++
      }
      assert.equal(g.runner.credits, spare - paid)
      assert.equal(g.runner.clicks, clicks - 1 - paid)
    }
    const move = next()
    assert.deepEqual(move.v.actions.map(a => a.kind), ['continue', 'jack-out'])
    assert.equal(g.run?.phase, 'movement')
    assert.deepEqual(g.run?.subs.map(s => s.fired), [false])
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, spare - paid)
    assert.equal(g.runner.clicks, clicks - 1 - paid)
    assert.deepEqual(move.v.rig.filter(p => p.id === 'jeitinho').map(p => p.uid), installed ? [installed] : [])
    assert.equal(move.v.runner.discard.length, installed ? 2 : 3)
    return { spare, clicks, first, declineFirst, paid, frames, passes, digest: digest.digest('hex') }
  }

  const rows = []
  for (const [spare, clicks] of [[0, 4], [1, 4], [2, 4], [2, 1], [2, 2]]) {
    for (const first of [0, 2]) {
      for (const decline of spare && clicks > 1 ? [false, true] : [false]) {
        const full = trace(spare, clicks, first, decline, 'full')
        assert.deepEqual(trace(spare, clicks, first, decline, 'headless'), full)
        rows.push(full)
      }
    }
  }
  return rows
}

const roots = process.argv.slice(2)
assert.equal(roots.length, 2)
const before = await compareRoot(roots[0])
assert.deepEqual(await compareRoot(roots[1]), before)
console.log(JSON.stringify({
  scenarios: before.length, frames: before.reduce((n, r) => n + r.frames, 0),
  forced: before.reduce((n, r) => n + r.passes, 0),
  digest: createHash('sha256').update(JSON.stringify(before)).digest('hex'),
}))
