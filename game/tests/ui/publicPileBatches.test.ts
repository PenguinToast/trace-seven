import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { compactView, restoreView } from '../../engine/recordedMessages.ts'
import { boardEvents } from '../../logEvents.ts'
import { asideAccess, asideReturns, coversAside } from '../../ui/table/asideAccess.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { publicPileBatches, type PublicPileBatch } from '../../ui/table/publicPileBatches.ts'
import { archivesFlips, latestArchivesFlips, zoneMoves } from '../../ui/table/zoneMoves.ts'

const samples = examples('publicPileBatches')
type Frame = ReturnType<typeof samples.frame>

test('An Archives breach identifies newly public copies even if the run ends in the same decision', () => {
  const first = { uid: 'sUaCutnJ_P4ii2', id: 'hedge_fund' }
  const second = { uid: '86UT8AlWwvFZes', id: 'hedge_fund' }
  const frame = samples.frame('archives-breach-identifies-newly-public/frame')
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
  assert.equal(archivesFlips(samples.view('archives-breach-identifies-newly-public/runner')), undefined)
  assert.deepEqual(latestArchivesFlips(samples.view('archives-breach-identifies-newly-public/runner')), frame.runner.archivesRevealed)
  assert.equal(archivesFlips(samples.view('archives-breach-identifies-newly-public/runner2')), undefined)
  assert.equal(latestArchivesFlips(samples.view('archives-breach-identifies-newly-public/runner2')), undefined)
})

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
  const replacement = { uid: '4Fm3phWnDRyggb', id: 'cleaver' }
  const before = samples.frame('the-price-shows-the-original/before')
  const reaction = samples.frame('the-price-shows-the-original/reaction')
  assert.equal(reaction.runner.focus?.id, 'strike_fund')
  assert.ok(samples.view('the-price-shows-the-original/choice').actions.some(a => a.card === replacement.uid))
  const after = samples.frame('the-price-shows-the-original/after')
  assert.ok(after.runner.rig.some(f => f.uid === replacement.uid && f.id === replacement.id))
  for (const next of [reaction, after])
    expectPublic(before, next, { side: 'runner', destination: 'discard', source: 'the_price', ids: ['overclock', 'overclock', 'strike_fund', 'cleaver'] })
  expectPublic(reaction, after)
})

test('A short Gachapon pile remains readable after every card has returned to a hidden stack', () => {
  const before = samples.frame('short-gachapon-pile-remains-readable/before')
  const aside = samples.frame('short-gachapon-pile-remains-readable/aside')
  const after = samples.frame('short-gachapon-pile-remains-readable/after')
  assert.equal(after.runner.runner.deck, 3)
  assert.ok(!after.runner.runner.other.some(f => f.otherZone === 'aside'))
  for (const next of [aside, after])
    expectPublic(before, next, { side: 'runner', destination: 'aside', source: 'gachapon', ids: ['overclock', 'overclock', 'sure_gamble'] })
  expectPublic(aside, after)
})

test('Deep Dive names only its own public list, even with a complete deck order available', () => {
  const before = samples.frame('deep-dive-names-only-its/before')
  const ids = before.omni.corp.deckOrder!.slice(0, 8)
  const after = samples.frame('deep-dive-names-only-its/after')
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
  const chooser = samples.view('deep-dive-counts-the-optional/chooser')
  const { items } = cardChoices(chooser, chooser.actions)!
  const ids = chooser.corp.other.map(f => f.id!)
  assert.ok(items.length < ids.length)
  assert.ok(coversAside(ids, items))
  assert.ok(!coversAside(ids, items.slice(1)))
  const first = samples.view('deep-dive-counts-the-optional/pick', 0)
  const second = samples.view('deep-dive-counts-the-optional/pick', 1)
  assert.equal(first.focus?.id, 'hedge_fund')
  assert.equal(second.focus?.id, 'offworld_office')
  const info = asideAccess(first)!
  assert.equal(info.index, 1)
  assert.deepEqual(asideAccess(second), { ...info, index: 2 })
  assert.equal(asideAccess(samples.view('deep-dive-counts-the-optional/corp')), undefined)
  const end = samples.view('deep-dive-counts-the-optional/end')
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
  const view = { ...samples.view('private-notes-cannot-divide-one/view'), logMessages: undefined }
  const action = { kind: 'play', id: 'ashen_epilogue', uid: 'card1', key: 'first-play-key' } as const
  const event = { kind: 'remove', side: 'runner', zone: 'deck', id: 'cleaver', action } as const
  const groups = publicPileBatches([
    { ...event, at: 1 }, { ...event, at: 4 },
    { ...event, at: 5, action: { ...action, key: 'next-play-key2' } },
  ], view)
  assert.deepEqual(groups.map(g => [g.source?.uid, g.ids.length]), [['card1', 2], ['card1', 1]])
})

test('Gachapon shows only the committed remainder as removed, preserving duplicate copies', () => {
  const aside = samples.frame('gachapon-shows-only-the-committed/aside')
  expectPublic(aside, samples.frame('gachapon-shows-only-the-committed/frame'), { side: 'runner', destination: 'removed', source: 'gachapon',
    fromAside: true, ids: ['overclock', 'overclock', 'sure_gamble'] })
})

test('Adjacent removals keep their own projected source, including anonymous and shared effects', () => {
  const view = samples.view('adjacent-removals-keep-their-own/view')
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
  const before = samples.frame('ashen-epilogue-shows-the-five/before')
  const after = samples.frame('ashen-epilogue-shows-the-five/after')
  const ids = after.runner.runner.other.filter(f => f.otherZone === 'removed' && f.id !== 'ashen_epilogue').map(f => f.id!)
  assert.equal(ids.length, 5)
  assert.ok(after.corp.runner.hand.length && after.corp.runner.hand.every(f => !f.id))
  expectPublic(before, after, { side: 'runner', destination: 'removed', source: 'ashen_epilogue', ids })
})

test('Private R&D looks never become public reveals, including in open recordings', () => {
  const before = samples.frame('private-looks-never-become-public/before')
  const decline = samples.view('private-looks-never-become-public/decline').actions.find(a => a.mode === 'decline')
  assert.ok(decline)
  const after = samples.frame('private-looks-never-become-public/after')
  const ids = after.omni.corp.deckOrder!.slice(0, 3)
  for (const seat of ['runner', 'omni', 'corp', 'spectator'] as const) {
    const looks = boardEvents(before[seat]!, after[seat]!).flatMap(e => e.kind === 'look' ? [e.ids] : [])
    assert.deepEqual(looks, seat === 'runner' || seat === 'omni' ? [ids] : [])
  }
  expectPublic(before, after)
})

test('Revealing three Stack cards leaves the choice entering Grip anonymous and a later single reveal linked', () => {
  const ids = ['cleaver', 'overclock', 'sure_gamble']
  const before = samples.frame('revealing-three-stack-cards-leaves/before')
  const after = samples.frame('revealing-three-stack-cards-leaves/after')
  expectPublic(before, after, { side: 'corp', destination: 'reveal', ids })
  const seen = after.runner.runner.hand.slice(-2)
  assert.deepEqual(seen.map(c => c.id), ['sure_gamble', 'sure_gamble'])
  for (const seat of ['corp', 'runner'] as const) {
    const events = boardEvents(before[seat], after[seat])
    const [pool] = publicPileBatches(events, after[seat])
    const { reveals, transfers } = zoneMoves(events, before[seat], after[seat], false, new Set(pool.events))
    assert.deepEqual(transfers.map(t => t.handUid), seat === 'runner' ? seen.map(c => c.uid) : [undefined, undefined])
    assert.equal(transfers[0].face, undefined)
    assert.deepEqual(reveals.map(r => r.id), ['sure_gamble'])
    assert.equal(reveals[0].move, transfers[1])
  }
})
