import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { boardEvents } from '../../logEvents.ts'
import { asideAccess, asideReturns, coversAside } from '../../ui/table/asideAccess.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { publicPileBatches, type PublicPileBatch } from '../../ui/table/publicPileBatches.ts'
import { archivesFlips, latestArchivesFlips, zoneMoves } from '../../ui/table/zoneMoves.ts'
import { add, fixture, install, start, step } from '../rulings/corpRulingsHelpers.ts'

type Game = ReturnType<typeof fixture>
type Frame = ReturnType<Game['frame']>

test('An Archives breach identifies newly public copies even if the run ends in the same decision', () => {
  const g = fixture(true)
  g.active = 'runner'
  const first = add(g, 'hedge_fund', 'discard')
  const second = add(g, 'hedge_fund', 'discard')
  first.faceup = second.faceup = false
  add(g, 'hedge_fund', 'discard').faceup = true
  start(g)
  const breach = () => {
    g.apply('runner', g.project('runner').actions.find(a => a.server === 'archives')!.key)
    step(g, 'continue')
  }
  breach()
  const frame = g.frame()
  for (const seat of ['runner', 'corp', 'spectator', 'omni'] as const) {
    const live = frame[seat]!
    for (const view of [live, restoreView(JSON.parse(JSON.stringify(compactView(live))))]) {
      assert.deepEqual(archivesFlips(view)?.map(f => f.uid), [second.uid, first.uid])
      assert.equal(archivesFlips({ ...view, statChanges: undefined }), undefined)
      const moved = { ...view, corp: { ...view.corp, discard: view.corp.discard.filter(f => f.uid !== first.uid) } }
      assert.deepEqual(archivesFlips(moved), view.archivesRevealed)
      assert.equal(archivesFlips({ ...moved, archivesRevealed: undefined }), undefined)
      assert.equal(view.logMessages!.filter(l => l.raw === 'Archives · Faceup · Hedge Fund, Hedge Fund').length, 1)
    }
  }
  step(g, 'credit')
  assert.equal(archivesFlips(g.project('runner')), undefined)
  assert.deepEqual(latestArchivesFlips(g.project('runner')), frame.runner.archivesRevealed)
  breach()
  assert.equal(archivesFlips(g.project('runner')), undefined)
  assert.equal(latestArchivesFlips(g.project('runner')), undefined)
})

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
  const uncaptioned = { ...after.omni, logMessages: undefined }
  const [direct] = publicPileBatches(events, uncaptioned)
  assert.deepEqual(direct.ids, ids)
  assert.equal(direct.source?.id, 'deep_dive')
  const legacy = { ...aside, ids: undefined, action: undefined }
  assert.deepEqual(publicPileBatches([legacy], after.omni)[0].ids, ids)
  assert.deepEqual(publicPileBatches([legacy], uncaptioned), [])
  assert.ok(zoneMoves([legacy], before.omni, uncaptioned).transfers.some(m => m.destination === 'aside'))
  // A silent event can't borrow the list at the same cursor.
  assert.deepEqual(publicPileBatches([{ ...legacy, offset: 1 }], after.omni), [])
  // "Capacitor" without its explicit ID could be the old Heist system.
  const ambiguous = JSON.parse(JSON.stringify(after.omni.logMessages,
    (key, value) => key === 'id' && value === 'capacitor' ? undefined : value))
  assert.deepEqual(publicPileBatches([legacy], { ...after.omni, logMessages: ambiguous }), [])
})

test('Deep Dive counts the optional pick and shuffles only the copies still set aside', () => {
  const g = fixture(true), dive = add(g, 'deep_dive')
  runnerTurn(g)
  for (const site of g.servers) g.flags['success:' + site.id] = 1
  step(g, 'credit')
  for (const id of ['hedge_fund', 'offworld_office', 'offworld_office']) add(g, id, 'deck')
  step(g, 'play', dive)
  const chooser = g.project('runner')
  const { items } = cardChoices(chooser, chooser.actions)!
  const ids = chooser.corp.other.map(f => f.id!)
  assert.ok(items.length < ids.length)
  assert.ok(coversAside(ids, items))
  assert.ok(!coversAside(ids, items.slice(1)))
  const pick = (id: string) => {
    g.apply('runner', g.project('runner').actions.find(a => a.id === id)!.key)
    return g.project('runner')
  }
  const first = pick('hedge_fund')
  g.apply('runner', first.actions.find(a => a.access === 'leave')!.key)
  const second = pick('offworld_office')
  const info = asideAccess(first)!
  assert.equal(info.index, 1)
  assert.deepEqual(asideAccess(second), { ...info, index: 2 })
  assert.equal(asideAccess(g.project('corp')), undefined)
  g.apply('runner', second.actions.find(a => a.access === 'steal')!.key)
  const end = g.project('runner')
  const events = boardEvents(second, end)
  const returned = asideReturns(second, end, events)!
  assert.equal(returned.faces.length, 7)
  assert.ok(returned.faces.some(f => f.uid === first.focus!.uid))
  assert.ok(returned.faces.some(f => f.id === second.focus!.id))
  assert.ok(!returned.faces.some(f => f.uid === second.focus!.uid))
  assert.equal(asideReturns(second, end, [{ ...returned.event, cause: undefined, action: undefined }]), undefined)
  assert.equal(asideReturns(second, { ...end, corp: { ...end.corp, deck: end.corp.deck - 1 } }, events), undefined)
})

test('private notes cannot divide one public pile or merge consecutive plays of the same copy', () => {
  const view = { ...fixture().project('runner'), logMessages: undefined }
  const action = { kind: 'play', id: 'ashen_epilogue', uid: 'card1', key: 'first-play-key' } as const
  const event = { kind: 'remove', side: 'runner', zone: 'deck', id: 'cleaver', action } as const
  const groups = publicPileBatches([
    { ...event, at: 1 }, { ...event, at: 4 },
    { ...event, at: 5, action: { ...action, key: 'next-play-key2' } },
  ], view)
  assert.deepEqual(groups.map(g => [g.source?.uid, g.ids.length]), [['card1', 2], ['card1', 1]])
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
  const batch = publicPileBatches([
    { ...removal, eventId: 'removal_first_id', cause: { ...first, playEvent: 'earlier_play_id' } },
    { ...removal, eventId: 'removal_second_id', cause: { ...first, playEvent: 'earlier_play_id' } },
    { ...removal, eventId: 'removal_third_id', cause: { ...first, playEvent: 'later_play_id_1' } },
  ], view)
  assert.deepEqual(batch.map(g => g.ids.length), [2, 1])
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
  const ids = g.corp.deck.slice(0, 3).map(c => c.id)
  for (const seat of ['runner', 'omni', 'corp', 'spectator'] as const) {
    const looks = boardEvents(before[seat]!, after[seat]!).flatMap(e => e.kind === 'look' ? [e.ids] : [])
    assert.deepEqual(looks, seat === 'runner' || seat === 'omni' ? [ids] : [])
  }
  assert.ok(!g.moveOutcomes.some(e => String(e.kind) === 'look'))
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
