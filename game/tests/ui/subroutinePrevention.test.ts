import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { canBreak } from '../../engine/breakPlan.ts'
import { boardEvents } from '../../engine/eventWindow.ts'
import { tableSounds } from '../../ui/audio/table.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { breakPrevention, exceptionQuotes, firingChoices } from '../../ui/table/subroutineChoices.ts'

const samples = examples('subroutinePrevention')

test('Both players hear and see an E3 break only if Tyr’s Hand lets it resolve', () => {
  const click = samples.view('both-players-hear-and-see/click').actions.find(a => a.breakQuote)!
  const ice = click.breakQuote!.ice
  const menu = (index: number) => {
    const v = samples.view('both-players-hear-and-see/corp', index)
    return breakPrevention(v.servers.flatMap(s => s.ice).find(t => t.uid === ice), v.actions)!
  }
  const v = samples.view('both-players-hear-and-see/runner')
  assert.equal(menu(0).offers[0].protectSub, 0)
  for (const [variant, prevent] of [true, false].entries()) {
    const before = samples.frame('both-players-hear-and-see/before')
    const { offers, skip } = menu(variant + 1)
    assert.equal(offers[0].protectSub, 1)
    assert.notEqual(offers[0].key, skip.key)
    for (const [index, side] of (['corp', 'runner'] as const).entries()) {
      const from = before[side], to = samples.view('both-players-hear-and-see/to', variant * 2 + index)
      assert.equal(to.runner.credits, v.runner.credits - 1)
      const target = to.servers.flatMap(s => s.ice).find(t => t.uid === ice)!
      assert.deepEqual(target.subs!.map(s => s.broken), [true, !prevent, false])
      const sound = tableSounds(from, to, boardEvents(from, to))
      assert.equal(sound.some(s => s.cue === 'break'), !prevent)
      const row = boardChanges(from, to).find(c => c.break)!
      assert.ok(row.label?.startsWith(prevent ? 'Break prevented' : 'Broke #2'))
    }
  }
})

test('A selected pair names the chosen Hook when Tyr’s Hand can save one pending row', () => {
  const v = samples.view('selected-pair-trashes-only-the/runner')
  const offers = exceptionQuotes(v, v.actions).filter(a => a.exceptSub !== undefined)
  const matching = (rows: number[]) => offers.filter(a => a.breakQuote && canBreak(a.breakQuote, rows))
  assert.equal(matching([0]).length, 0)
  assert.equal(matching([0, 1, 2]).length, 0)
  assert.equal(matching([0, 2]).length, 2)
  const [spare, source] = v.rig
  assert.ok(matching([0, 2]).some(a => a.card === source.uid))
  const c = samples.view('selected-pair-trashes-only-the/corp')
  assert.equal(c.focus?.id, 'tyrs_hand')
  const ice = c.servers.flatMap(s => s.ice).find(t => t.uid === c.run?.ice)
  const menu = breakPrevention(ice, c.actions)!
  assert.ok(menu.offers.every(a => a.breakingCard === source.uid))
  assert.deepEqual(menu.offers.map(a => a.protectSub), [0, 2])
  const v2 = samples.view('selected-pair-trashes-only-the/v2')
  assert.deepEqual(v2.rig.map(f => f.uid), [spare.uid])
  assert.equal(v2.runner.discard.at(-1)?.id, source.id)
  assert.deepEqual(v2.servers.flatMap(s => s.ice).find(t => t.uid === v2.run?.ice)?.subs?.map(s => s.broken),
    [true, false, true])
  const all = exceptionQuotes(v2, v2.actions).filter(a => a.card === spare.uid && a.breakQuote && canBreak(a.breakQuote, [1]))
  assert.equal(all.length, 1)
})

test('Street Magic keeps identical subroutines distinct after ordering one and resuming', () => {
  const rows = (index: number) => {
    const v = samples.view('street-magic-keeps-identical-subroutines/runner', index)
    return firingChoices(v.servers.flatMap(s => s.ice).find(f => f.uid === v.run?.ice), v.actions.toReversed())!
  }
  const before = rows(0)
  assert.equal(before[1].sub.label, before[2].sub.label)
  assert.notEqual(before[1].action!.key, before[2].action!.key)
  const after = rows(1)
  assert.deepEqual(after.map(r => r.action?.orderSub), [0, undefined, 2])
})
