import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { boardEvents } from '../../logEvents.ts'
import { publicPileBatches, type PublicPileBatch } from '../../ui/table/publicPileBatches.ts'
import { zoneMoves } from '../../ui/table/zoneMoves.ts'
import { add, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

type Game = ReturnType<typeof fixture>
type Frame = ReturnType<Game['frame']>

function runnerTurn(g: Game) {
  start(g)
  for (let n = 0; n < 3; n++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('corp').decision === 'corp') step(g, 'select')
}

function expectPublic(before: Frame, after: Frame, ...expected: (Omit<PublicPileBatch, 'events' | 'source'> & { source?: string })[]) {
  for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
    const live = after[seat]!
    for (const view of [live, restoreView(JSON.parse(JSON.stringify(compactView(live))))]) {
      const events = boardEvents(before[seat]!, view)
      const batches = publicPileBatches(events, view)
      assert.deepEqual(batches.map(({ side, destination, ids, source, fromAside }) => ({
        side, destination, ids, ...source && { source: source.id }, ...fromAside && { fromAside },
      })), expected, seat)
      // Only these particular events can relinquish their individual flights.
      for (const batch of batches)
        assert.ok(batch.events.length && batch.events.every(e => events.includes(e)))
    }
  }
}

test('The Price shows the original four copies even across a nested trigger and an immediate install', () => {
  const g = fixture(true), price = add(g, 'the_price')
  add(g, 'cleaver', 'discard')
  const replacement = add(g, 'cleaver', 'deck')
  for (const id of ['strike_fund', 'overclock', 'overclock']) add(g, id, 'deck')
  runnerTurn(g)
  const before = g.frame()
  step(g, 'play', price)
  const reaction = g.frame()
  assert.equal(reaction.runner.focus?.id, 'strike_fund')
  g.apply('runner', reaction.runner.actions[0].key)
  const choice = g.project('runner').actions.find(a => a.card === replacement.uid)!
  g.apply('runner', choice.key)
  assert.equal(replacement.zone, 'installed')
  const after = g.frame()
  for (const next of [reaction, after])
    expectPublic(before, next, { side: 'runner', destination: 'discard', source: 'the_price', ids: ['overclock', 'overclock', 'strike_fund', 'cleaver'] })
  expectPublic(reaction, after)
})

test('A short Gachapon pile remains readable after every card has returned to a hidden stack', () => {
  const g = fixture(true), toy = install(g, 'gachapon')
  for (const card of [...g.runner.deck]) g.move(card, 'discard')
  for (const id of ['sure_gamble', 'overclock', 'overclock']) add(g, id, 'deck')
  runnerTurn(g)
  const before = g.frame()
  step(g, 'ability', toy)
  const aside = g.frame()
  for (let n = 0; g.project('runner').phase === 'choice' && n < 4; n++)
    g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(g.runner.deck.length, 3)
  assert.ok(!g.runner.other.some(c => c.zone === 'aside'))
  const after = g.frame()
  for (const next of [aside, after])
    expectPublic(before, next, { side: 'runner', destination: 'aside', source: 'gachapon', ids: ['overclock', 'overclock', 'sure_gamble'] })
  expectPublic(aside, after)
})

test('Deep Dive names only its own public list, even with a complete deck order available', () => {
  const g = fixture(true), dive = add(g, 'deep_dive')
  runnerTurn(g)
  for (const server of g.servers) g.flags['success:' + server.id] = 1
  step(g, 'credit')
  add(g, 'capacitor', 'deck')
  const ids = g.corp.deck.slice(0, 8).map(c => c.id)
  const before = g.frame()
  step(g, 'play', dive)
  const after = g.frame()
  expectPublic(before, after, { side: 'corp', destination: 'aside', source: 'deep_dive', ids })
  assert.ok(before.omni && after.omni)
  const events = boardEvents(before.omni, after.omni)
  const aside = events.find(e => e.kind === 'aside')!
  const legacy = { ...after.omni, logMessages: undefined }
  assert.deepEqual(publicPileBatches(events, legacy), [])
  assert.ok(zoneMoves(events, before.omni, legacy).transfers.some(m => m.destination === 'aside'))
  // A silent event can't borrow the list at the same cursor.
  assert.deepEqual(publicPileBatches([{ ...aside, offset: 1 }], after.omni), [])
  // "Capacitor" without its explicit ID could be the old Heist system.
  const ambiguous = JSON.parse(JSON.stringify(after.omni.logMessages,
    (key, value) => key === 'id' && value === 'capacitor' ? undefined : value))
  assert.deepEqual(publicPileBatches(events, { ...after.omni, logMessages: ambiguous }), [])
})

test('Gachapon shows only the committed remainder as removed, preserving duplicate copies', () => {
  const g = fixture(true), toy = install(g, 'gachapon')
  runnerTurn(g)
  for (const id of ['sure_gamble', 'overclock', 'overclock', 'sure_gamble', 'overclock', 'overclock'])
    add(g, id, 'deck')
  step(g, 'ability', toy)
  const aside = g.frame()
  for (let n = 0; g.project('runner').phase === 'choice' && n < 6; n++) {
    expectPublic(aside, g.frame())
    g.apply('runner', g.project('runner').actions[0].key)
  }
  expectPublic(aside, g.frame(), { side: 'runner', destination: 'removed', source: 'gachapon',
    fromAside: true, ids: ['overclock', 'overclock', 'sure_gamble'] })
})

test('Adjacent removals keep their own projected source, including anonymous and shared effects', () => {
  const g = fixture(true), view = g.project('corp')
  const removal = { kind: 'remove', side: 'runner', zone: 'deck', id: 'cleaver', at: 1 } as const
  const first = { kind: 'card', id: 'ashen_epilogue', uid: 'first' } as const
  const next = { ...first, uid: 'next' }
  const groups = publicPileBatches([
    { ...removal, cause: first },
    { ...removal, cause: next },
    { ...removal, cause: { kind: 'hidden' } },
    { ...removal, cause: { kind: 'sources', sources: [first, next] } },
    { ...removal, id: undefined, cause: first },
  ], view)
  assert.deepEqual(groups.map(g => [g.source, g.ids.length]), [[first, 1], [next, 1], [undefined, 2]])
})

test('Ashen Epilogue shows the five public removals while the draw stays private', () => {
  const g = fixture(true), event = add(g, 'ashen_epilogue')
  runnerTurn(g)
  const before = g.frame()
  step(g, 'play', event)
  const after = g.frame()
  const ids = g.runner.other.filter(c => c.marks.removed && c !== event).map(c => c.id)
  assert.equal(ids.length, 5)
  assert.ok(after.corp.runner.hand.length && after.corp.runner.hand.every(f => !f.id))
  expectPublic(before, after, { side: 'runner', destination: 'removed', source: 'ashen_epilogue', ids })
})

test('Private R&D looks never become public reveals, including in open recordings', () => {
  const g = fixture(true), skim = add(g, 'chrysopoeian_skimming')
  runnerTurn(g)
  const before = g.frame()
  step(g, 'play', skim)
  const decline = g.project('corp').actions.find(a => a.mode === 'decline')
  if (decline) g.apply('corp', decline.key)
  const after = g.frame()
  assert.ok(boardEvents(before.runner, after.runner).some(e => e.kind === 'reveal'))
  expectPublic(before, after)
})

test('Revealing three Stack cards leaves the choice entering Grip anonymous and a later single reveal linked', () => {
  const g = fixture(true)
  const group = ['cleaver', 'overclock', 'sure_gamble'].map(id => add(g, id, 'deck'))
  const single = add(g, 'sure_gamble', 'deck')
  const before = g.frame()
  g.revealCards('corp', group)
  g.move(group[2], 'hand')
  g.revealCards('runner', [single])
  g.move(single, 'hand')
  const after = g.frame()
  expectPublic(before, after, { side: 'corp', destination: 'reveal', ids: group.map(c => c.id) })
  for (const seat of ['corp', 'runner'] as const) {
    const events = boardEvents(before[seat], after[seat])
    const [pool] = publicPileBatches(events, after[seat])
    const { reveals, transfers } = zoneMoves(events, before[seat], after[seat], false, new Set(pool.events))
    assert.deepEqual(transfers.map(t => t.handUid), seat === 'runner' ? [group[2].uid, single.uid] : [undefined, undefined])
    assert.equal(transfers[0].face, undefined)
    assert.deepEqual(reveals.map(r => r.id), [single.id])
    assert.equal(reveals[0].move, transfers[1])
  }
})
