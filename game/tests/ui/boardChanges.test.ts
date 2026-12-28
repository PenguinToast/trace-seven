import { examples } from './examples.ts'
import type { View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { eventRef } from '../../engine/eventWindow.ts'
import { msg } from '../../engine/messages.ts'
import { positionBudget, view as validView } from '../../engine/replayBoard.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import * as L from '../../engine/logMessages.ts'
import { checkStats } from '../audit/boardAudit.ts'
import { boardEvents } from '../../logEvents.ts'
import { tableSounds } from '../../ui/audio/table.ts'
import { motionTargets } from '../../ui/table/motionTargets.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { subroutineChange } from '../../ui/table/subroutineChanges.ts'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'

const samples = examples('boardChanges')

test('A trash highlights the committed pile even if a reaction has already emptied it', () => {
  const frame = samples.frame('installing-publicly-known-ice-from/before')
  for (const seat of ['corp', 'runner'] as const) {
    const before = { ...frame[seat], events: [], eventCount: 0 }
    for (const destination of [undefined, 'deck'] as const) {
      const changes = boardChanges(before, { ...before, eventCount: 1, events: [
        { kind: 'trash', side: 'corp', zone: 'root', at: 0, id: 'marilyn_campaign', destination },
      ] })
      const piles = changes.filter(c => c.side === 'corp' && (c.target === 'deck' || c.target === 'discard'))
      assert.deepEqual(piles.map(c => c.target), [destination ?? 'discard'])
      assert.ok(piles[0].label?.includes(cards.marilyn_campaign.title))
    }
  }
})

// Some samples were taken partway through the same decision. The source
// views shared the prefix by reference. Only later receipts belong to the
// second animation, even after serializing the samples independently.
function continueDecision(before: View, after: View) {
  const count = before.boardReceipts!.length
  assert.deepEqual(after.boardReceipts!.slice(0, count), before.boardReceipts)
  return boardChanges(before, { ...after, boardReceipts: after.boardReceipts!.slice(count) })
}


test('Using the last free unit or losing it to a lower limit fills memory only once', () => {
  const room = samples.frame('using-the-last-free-unit/room')
  const full = samples.frame('using-the-last-free-unit/full')
  const expanded = samples.frame('using-the-last-free-unit/expanded')
  const packed = samples.frame('using-the-last-free-unit/packed')
  const over = samples.frame('using-the-last-free-unit/over')
  const legal = samples.frame('using-the-last-free-unit/legal')
  for (const seat of ['corp', 'runner'] as const) {
    const transition = (a: typeof room, b: typeof room) => boardChanges(a[seat], b[seat]).find(c => c.memory)?.memory
    assert.deepEqual(transition(room, full), { from: 2, to: 4, oldLimit: 4, limit: 4, filled: true })
    assert.equal(transition(full, expanded)?.filled, false)
    assert.equal(transition(expanded, legal)?.filled, true)
    assert.equal(transition(packed, over)?.filled, false)
    assert.equal(transition(over, legal)?.filled, false)
    assert.equal(transition(full, legal), undefined)
  }
})

test('Only a recorded hand limit change traces a card. A gap or old board still shows the new limit', () => {
  const doc = { uid: '86UT8AlWwvFZes', id: 'dr_vientiane_keeling', server: 'remote1' }
  const even = samples.frame('only-recorded-hand-limit-change/even')
  const reduced = samples.frame('only-recorded-hand-limit-change/reduced')
  for (const side of ['corp', 'runner'] as const) {
    const recorded = boardChanges(even[side], reduced[side]).find(c => c.handLimit)!
    assert.deepEqual(recorded.handLimit, { from: 5, to: 4, source: { id: doc.id, uid: doc.uid } })
    const gap = boardChanges(even[side], reduced[side], false).find(c => c.handLimit)!
    assert.deepEqual(gap.handLimit, { from: 5, to: 4 })
    assert.deepEqual(gap.parts, recorded.parts)
    const old = boardChanges(even[side], { ...reduced[side], statChanges: undefined }).find(c => c.handLimit)!
    assert.deepEqual(old.handLimit, gap.handLimit)
    assert.equal(old.label, 'Hand limit 4')
    assert.equal(old.logAt, undefined)
  }
})

test('Marrow increases the limit by two after core damage, without attributing the net effect to just one modifier', () => {
  const before = samples.frame('marrow-increases-the-limit-two/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const change = boardChanges(before[side], samples.view('marrow-increases-the-limit-two/change', index)).find(c => c.handLimit)
    assert.deepEqual(change?.handLimit, { from: 5, to: 7 })
    assert.equal(change?.label, 'Hand limit 7 · Marrow +3 · Core damage −1')
  }
})

test('After Light the Fire! leaves play the hand limit and its animation refer to the same core hit', () => {
  const before = samples.frame('after-light-the-fire-leaves/before')
  for (const [index, seat] of (['corp', 'runner'] as const).entries()) {
    const now = samples.view('after-light-the-fire-leaves/now', index)
    const hit = now.events!.find(e => e.kind === 'damage')!
    const change = boardChanges(before[seat], now).find(c => c.handLimit)!
    assert.equal(change.handLimit?.damageEvent, eventRef(now, hit))
    assert.equal(change.parts?.[0].logAt, hit.at)
    const silent = { ...now, log: [], logMessages: [], logCount: 0, events: now.events!.map(e => ({ ...e, at: 0 })) }
    assert.deepEqual(boardChanges(before[seat], silent).find(c => c.handLimit)?.handLimit, change.handLimit)
    const old = boardChanges(before[seat], { ...now, statChanges: undefined }).find(c => c.handLimit)!
    assert.deepEqual(old.handLimit, { from: 5, to: 4 })
  }
})

test('Otto Campaign transfers only its final two clicks after the normal turn refresh', () => {
  const otto = { uid: '86UT8AlWwvFZes', id: 'otto_campaign', server: 'remote1' }
  const before = samples.frame('otto-campaign-transfers-only-its/before')
  for (const [index, seat] of (['corp', 'runner'] as const).entries()) {
    const changes = boardChanges(before[seat], samples.view('otto-campaign-transfers-only-its/changes', index))
    assert.ok(changes.some(c => c.target === 'turn'))
    assert.deepEqual(changes.find(c => c.clicks)?.clicks, {
      from: 3, to: 5,
      effects: [{ side: 'corp', before: 3, amount: 2, source: { uid: otto.uid, id: otto.id } }],
    })
  }
})

test('Both seats see the same mark once per turn even if they miss the intervening Corp turn', () => {
  const marked = samples.frame('both-seats-see-the-same/marked')
  const sameTurn = samples.frame('both-seats-see-the-same/sameTurn')
  const nextTurn = samples.frame('both-seats-see-the-same/nextTurn')
  for (const side of ['corp', 'runner'] as const) {
    assert.ok(!boardChanges(marked[side], sameTurn[side]).some(c => c.target === 'mark'))
    const marks = boardChanges(sameTurn[side], nextTurn[side]).filter(c => c.target === 'mark')
    assert.deepEqual(marks.map(c => [c.side, c.server]), [['runner', 'rd']])
  }
})

test('Installing publicly known ice from Archives never identifies the new facedown card', () => {
  const ice = { uid: 'sUaCutnJ_P4ii2', id: 'karuna' }
  const before = samples.frame('installing-publicly-known-ice-from/before')
  const after = samples.frame('installing-publicly-known-ice-from/after')
  const changes = boardChanges(before.runner, after.runner)
  const installed = after.runner.servers.find(s => s.id === 'hq')!.ice[0]
  assert.notEqual(installed.uid, ice.uid)
  assert.ok(changes.some(c => c.uid === installed.uid && c.label?.includes('HQ')))
  assert.ok(changes.some(c => c.target === 'discard' && c.side === 'corp'))
  assert.ok(!changes.some(c => c.label?.includes(cards[ice.id].title)))
  assert.ok(boardChanges(before.corp, after.corp).some(c => c.label?.includes(cards[ice.id].title)))
  assert.deepEqual(boardChanges(before.corp, after.runner), [])
  assert.ok(boardChanges(after.runner, samples.view('installing-publicly-known-ice-from/runner')).some(c =>
    c.label?.includes(cards[ice.id].title) && c.label.includes('Rezzed'),
  ))
})

test('A root design needs both a rez receipt and a public face on that copy', () => {
  const initial = samples.frame('root-design-needs-both-rez/initial')
  const asset = { uid: '86UT8AlWwvFZes', id: 'superdeep_borehole', server: 'remote1' }
  const installed = samples.frame('root-design-needs-both-rez/installed')
  const active = samples.frame('root-design-needs-both-rez/active')
  const down = samples.frame('root-design-needs-both-rez/down')
  for (const seat of ['corp', 'runner'] as const) {
    const id = (from: typeof installed.runner, to: typeof installed.runner) =>
      boardChanges(from, to).find(c => c.uid === asset.uid && c.rootPower)?.rootPower?.rezzedId
    assert.equal(id(initial[seat], installed[seat]), undefined)
    assert.equal(id(installed[seat], active[seat]), asset.id)
    assert.equal(id(installed[seat], { ...active[seat], boardReceipts: undefined }), undefined)
    assert.equal(id(installed[seat], down[seat]), undefined)
    assert.equal(id(active[seat], down[seat]), undefined)
  }
})

test('Rezzing a second Nico keeps its prior face private and its loaded credits on the correct copy', () => {
  const initial = samples.frame('rezzing-second-nico-keeps-its/initial')
  const nico = { uid: '-zgnpsCwyWYB3F', id: 'nico_campaign', server: 'remote2' }
  const installed = samples.frame('rezzing-second-nico-keeps-its/installed')
  const active = samples.frame('rezzing-second-nico-keeps-its/active')
  const offline = samples.frame('rezzing-second-nico-keeps-its/offline')
  for (const side of ['corp', 'runner'] as const) {
    const rezzes = boardChanges(installed[side], active[side]).filter(c => c.rootPower)
    assert.equal(rezzes.length, 1)
    const [change] = rezzes
    assert.equal(change.uid, nico.uid)
    assert.equal(change.rootPower?.viewer, side)
    assert.deepEqual(change.rootPower?.from, side === 'corp'
      ? { uid: nico.uid, id: nico.id, facedown: true } : { uid: nico.uid })
    assert.deepEqual(change.counters, [{ kind: 'credit', amount: 9 }])
    // A single update containing the install and rez has no previous card to turn over.
    assert.ok(!boardChanges(initial[side], active[side]).some(c => c.rootPower))
    const down = boardChanges(active[side], offline[side]).filter(c => c.rootPower)
    assert.deepEqual(down.map(c => [c.uid, c.rootPower?.from.id, c.rootPower?.from.rezzed]),
      [[nico.uid, nico.id, true]])
    assert.ok(!boardChanges(installed[side], offline[side]).some(c => c.rootPower))
  }
  const later = continueDecision(offline.runner, samples.view('rezzing-second-nico-keeps-its/later'))
  assert.ok(!later.some(c => c.rootPower || c.label?.includes(cards[nico.id].title)))
})

test('A hosted rez turns only the selected copy and starts with what that seat could see', () => {
  const host = { uid: '86UT8AlWwvFZes', id: 'full_immersion_recstudio', server: 'remote1' }
  const empty = samples.frame('hosted-rez-turns-only-the/empty')
  const pad = { uid: 'sYwrQ8o_8T8CXl', id: 'pad_campaign' }
  const hidden = samples.frame('hosted-rez-turns-only-the/hidden')
  const shown = samples.frame('hosted-rez-turns-only-the/shown')
  for (const side of ['corp', 'runner'] as const) {
    const turns = boardChanges(hidden[side], shown[side]).filter(c => c.turnFrom)
    assert.deepEqual(turns.map(c => [c.uid, c.side, c.turnFrom?.uid, c.turnFrom?.id]),
      [[host.uid, 'corp', pad.uid, side === 'corp' ? pad.id : undefined]])
    assert.ok(!boardChanges(empty[side], shown[side]).some(c => c.turnFrom))
  }
})

test('Leech weakens the ice once, while a pump and the end of the encounter keep their own feedback', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'palisade', server: 'remote1' }
  const encounter = samples.frame('leech-weakens-the-ice-once/encounter')
  const weakened = samples.frame('leech-weakens-the-ice-once/weakened')
  const pumped = samples.frame('leech-weakens-the-ice-once/pumped')
  const passed = samples.frame('leech-weakens-the-ice-once/passed')
  for (const side of ['runner', 'corp'] as const) {
    const rolls = (a: typeof encounter, b: typeof encounter) =>
      boardChanges(a[side], b[side]).filter(c => c.strength).map(c => [c.uid, c.strength])
    assert.deepEqual(rolls(encounter, weakened), [[ice.uid, { from: 4, to: 3 }]])
    assert.deepEqual(rolls(weakened, pumped), [])
    assert.deepEqual(rolls(pumped, passed), [])
  }
})

test('Identical granted instructions follow the receipt through insertions, removals and rewrites', () => {
  const ice = { id: 'eli_1_0', uid: '86UT8AlWwvFZes', rezzed: true }
  const core = msg('{0} core damage', 1), end = msg('End the run.')
  const one = [core, end, end], two = [core, ...one]
  const stat = { side: 'corp', uid: ice.uid, cause: { kind: 'hidden' }, stat: 'subroutines' } as const
  const addition = { ...stat, from: one, to: two, previousRows: [null, 0, 1, 2] }
  const add = subroutineChange(ice, ice, false, addition)!
  assert.deepEqual(add.incoming, [0])
  assert.deepEqual(add.shifted, [1, 2, 3])
  const remove = subroutineChange(ice, ice, false, { ...stat, from: two, to: one, previousRows: [1, 2, 3] })!
  assert.deepEqual(remove.removed.map(r => r.index), [0])
  assert.deepEqual(remove.shifted, [0, 1, 2])
  const mixed = subroutineChange(ice, ice, false, { ...stat, from: [end], to: [core, core], previousRows: [null, 0] })!
  assert.deepEqual(mixed.incoming, [0, 1])
  assert.deepEqual(mixed.removed, [])
  assert.equal(mixed.caption, '+1 subroutine · 1 changed')

  // A skipped frame or an older recording can still identify the duplicate
  // by its encounter handle. Without either, retain the legacy approximation.
  const face = (ids: string[]) => ({ ...ice, subs: ids.map(rowId => ({
    rowId, label: 'Same', labelMessage: core, broken: false, fired: false,
  })) })
  const older = 'aaaaaaaaaaaaaa', newer = 'bbbbbbbbbbbbbb'
  const before = face([older]), after = face([newer, older])
  const legacy = { ...stat, from: [core], to: [core, core] }
  assert.deepEqual(subroutineChange(before, after, false)?.incoming, [0])
  assert.deepEqual(subroutineChange(before, after, false, legacy)?.incoming, [0])
  assert.deepEqual(subroutineChange(ice, ice, false, legacy)?.incoming, [1])

  const sample = samples.frame('hush-removes-all-four-gained/liveRows').runner
  const check = (previousRows: (number | null)[]) => validView(structuredClone({
    ...sample, statChanges: [{ ...addition, previousRows }],
  }), positionBudget())
  assert.ok(check(addition.previousRows))
  assert.ok(!check([null, 0, 0, 1]))
  assert.ok(!check([null, 0, 1, 3]))
  assert.ok(!check([null, 0, 1]))
})

test('Hush removes all four gained instructions, including a broken one, and renumbers the printed one', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'envelopment', server: 'rd' }
  const hush = { uid: 'cMp7hLXXCBt8vO', id: 'hush' }
  const liveRows = samples.frame('hush-removes-all-four-gained/liveRows')
  const broken = samples.frame('hush-removes-all-four-gained/broken')
  const choosing = samples.frame('hush-removes-all-four-gained/choosing')
  for (const [index, side] of (['runner', 'corp'] as const).entries()) {
    assert.ok(!boardChanges(liveRows[side], broken[side]).some(c => c.subroutines))
    const edit = boardChanges(choosing[side], samples.view('hush-removes-all-four-gained/edit', index)).find(c => c.uid === ice.uid)?.subroutines
    assert.ok(edit)
    assert.deepEqual(edit.source, L.card(cards[hush.id]))
    assert.equal(edit.repeated, 'End the run.')
    assert.deepEqual(edit.removed.map(r => r.index), [0, 1, 2, 3])
    assert.deepEqual(edit.shifted, [0])
    assert.deepEqual(edit.incoming, [])
    // An older replay knows which card is now hosted, but has no
    // destination receipt or instruction source. Keep both changes.
    const view = samples.view('hush-removes-all-four-gained/view', index)
    const events = view.events?.map(e => e.kind === 'install' ? { ...e, host: undefined } : e)
    const old = boardChanges(choosing[side], { ...view, events, statChanges: undefined })
    const landing = old.flatMap(c => c.parts ?? [c]).find(c => c.standalone === 'hosting')
    assert.ok(landing && landing.label?.includes('Envelopment'))
    assert.equal(landing.logAt, undefined)
    const splice = old.find(c => c.subroutines)?.subroutines
    assert.equal(splice?.removed.length, 4)
    assert.equal(splice?.source, undefined)
  }
})

test('Smart timing can add and rewrite instructions together, without announcing their routine expiry', () => {
  for (const [variant, bankhar] of [false, true].entries()) {
    const start = samples.frame('smart-timing-can-add-and/start', variant)
    const encounter = samples.frame('smart-timing-can-add-and/encounter', variant)
    for (const [index, side] of (['runner', 'corp'] as const).entries()) {
      const edit = boardChanges(start[side], encounter[side]).find(c => c.subroutines)?.subroutines
      assert.deepEqual(edit?.incoming, bankhar ? [0, 1] : [0])
      assert.deepEqual(edit.shifted, bankhar ? [] : [1])
      assert.equal(edit.caption, bankhar ? '+1 subroutine · 1 changed' : '+1 subroutine')
      assert.ok(!boardChanges(encounter[side], samples.view('smart-timing-can-add-and/view', variant * 2 + index)).some(c => c.subroutines))
    }
  }
})

test('Advancing Pharos can change both its strength and its counters, but only while rezzed', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'pharos', server: 'rd' }
  const facedown = samples.frame('advancing-pharos-can-change-both/facedown')
  const active = samples.frame('advancing-pharos-can-change-both/active')
  const stronger = samples.frame('advancing-pharos-can-change-both/stronger')
  for (const side of ['runner', 'corp'] as const) {
    const change = boardChanges(active[side], stronger[side]).find(c => c.uid === ice.uid)
    assert.deepEqual(change?.strength, { from: 5, to: 10 })
    assert.deepEqual(change?.counters, [{ kind: 'advancement', amount: 1 }])
    assert.ok(!boardChanges(facedown[side], stronger[side]).some(c => c.strength))
  }
})

test('A consecutive advancement animates the recorded values. A gap changes the animation but never the receipt', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'pharos', server: 'rd' }
  const prior = samples.view('consecutive-advancement-animates-the-recorded/prior')
  const before = structuredClone(prior)
  const stale = before.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
  stale.strength = 3
  stale.counters!.advancement = 1
  const after = samples.view('consecutive-advancement-animates-the-recorded/after')
  const liveChange = boardChanges(before, after).find(c => c.strength)!
  const gap = boardChanges(before, after, false).find(c => c.strength)!
  assert.deepEqual(liveChange.strength, { from: 5, to: 10 })
  assert.deepEqual(liveChange.counters, [{ kind: 'advancement', amount: 1 }])
  assert.deepEqual(gap.strength, { from: 3, to: 10 })
  assert.deepEqual(gap.counters, [{ kind: 'advancement', amount: 2 }])
  assert.equal(gap.advanceFrom, undefined)
  assert.deepEqual(gap.parts?.map(c => [c.logAt, c.label]), liveChange.parts?.map(c => [c.logAt, c.label]))
  assert.equal(liveChange.parts?.find(c => c.standalone)?.label, 'Pharos · +5 strength')
  const missing = { ...after, boardReceipts: after.boardReceipts?.filter(r => r.kind !== 'counter') }
  assert.throws(() => checkStats(prior, missing), /Unrecorded advancement/)
  assert.ok(!boardChanges(prior, missing).some(c => c.counters))
})

test('Gaining and spending the same counter keeps both captions without animating a net change', () => {
  const program = { uid: 'sUaCutnJ_P4ii2', id: 'conduit' }
  const before = samples.view('gaining-and-spending-the-same/before')
  const after = samples.view('gaining-and-spending-the-same/after')
  const result = boardChanges(before, after).find(c => c.uid === program.uid)!
  assert.equal(result.counters, undefined)
  assert.deepEqual(result.parts?.map(c => [c.logAt, c.label]), [
    [before.logCount! + 1, 'Conduit · +1 virus'],
    [before.logCount! + 2, 'Conduit · −1 virus'],
  ])
})

test('An unrelated counter on the same copy cannot own a strength change or an equal change in subroutines', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'pharos', server: 'rd' }
  const before = samples.view('unrelated-counter-the-same-copy/before')
  const after = structuredClone(samples.view('unrelated-counter-the-same-copy/after'))
  const face = after.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
  face.strength = face.strength! + 1
  face.subs!.pop()
  const rows = summarizeChanges(before, after).rows
  assert.ok(rows.some(r => r.logAt === after.logCount))
  for (const reason of ['strength modifier', 'subroutine changes'])
    assert.ok(rows.some(r => r.standalone === reason && r.logAt === undefined))
})

test('Returns explain each pile gain once, with the previous ice face private to the Corp', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'karuna', server: 'rd' }
  const before = samples.frame('returns-explain-each-pile-gain/before')
  const after = samples.frame('returns-explain-each-pile-gain/after')
  for (const side of ['runner', 'corp'] as const) {
    const changes = boardChanges(before[side], after[side])
    const piles = changes.filter(c => (c.target === 'hand' || c.target === 'deck') && c.label)
    assert.deepEqual(piles.map(c => c.compactLabel), [
      (side === 'corp' ? cards[ice.id].title : 'Unrezzed ice') + ' → HQ',
      'Conduit → Stack',
    ])
    assert.equal(piles[0].label?.includes(cards[ice.id].title), side === 'corp')
  }
})

test('A simultaneous derez names each public ice without identifying later changes to facedown cards', () => {
  const ice = [{ uid: '86UT8AlWwvFZes', id: 'palisade', server: 'hq' }, { uid: '-zgnpsCwyWYB3F', id: 'karuna', server: 'hq' }]
  const before = samples.frame('simultaneous-derez-names-each-public/before')
  const after = samples.frame('simultaneous-derez-names-each-public/after')
  for (const side of ['runner', 'corp'] as const) {
    const changes = boardChanges(before[side], after[side])
    for (const p of ice) assert.ok(changes.some(c => c.uid === p.uid && c.label === cards[p.id].title + ' · Derezzed'))
  }
  const later = continueDecision(after.runner, samples.view('simultaneous-derez-names-each-public/later')).find(c => c.uid === ice[0].uid)
  assert.equal(later?.label, 'Ice · HQ · +1 virus')
})

test('Virus spending on Botulus pulses its socket, separately from the ice', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'karuna', server: 'rd' }
  const botulus = { uid: '4Fm3phWnDRyggb', id: 'botulus' }
  const before = samples.frame('virus-spending-botulus-pulses-its/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const changes = continueDecision(before[side], samples.view('virus-spending-botulus-pulses-its/changes', index))
    assert.ok(changes.some(c => c.side === 'runner' && c.uid === ice.uid && c.label === 'Botulus · −1 virus'))
    assert.deepEqual(changes.filter(c => c.uid === ice.uid && c.counters).map(c => [c.hosted, c.counters]),
      [[botulus.uid, [{ kind: 'virus', amount: -1 }]]])
    assert.ok(changes.some(c => c.label === 'Broke #1 · 1 live · Botulus → Karunā'))
  }
})

test('Power and virus gains follow the recorded card to the exact copy, never a coincident change', () => {
  const chip = { uid: 'sUaCutnJ_P4ii2', id: 'friday_chip' }, second = { uid: '4Fm3phWnDRyggb', id: 'leech' }
  const orca = { uid: '-zgnpsCwyWYB3F', id: 'orca' }, blade = { uid: 'cMp7hLXXCBt8vO', id: 'airbladex_jsrf_ed' }
  const before = samples.frame('power-and-virus-gains-follow/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const after = samples.view('power-and-virus-gains-follow/after', index)
    const routes = boardChanges(before[side], after).filter(c => c.counterFrom)
    assert.equal(routes.length, 2)
    assert.deepEqual(routes.find(c => c.uid === second.uid)?.counterFrom, { kind: 'virus', uid: chip.uid })
    assert.deepEqual(routes.find(c => c.uid === blade.uid)?.counterFrom, { kind: 'power', uid: orca.uid })
    assert.ok(!boardChanges(before[side], after, false).some(c => c.counterFrom))
    const unlinked = { ...after, boardReceipts: after.boardReceipts!.map(r => ({ ...r, event: undefined })) }
    assert.ok(!boardChanges(before[side], unlinked).some(c => c.counterFrom))
    const concealed = { ...after, rig: after.rig.map(f =>
      f.uid === chip.uid || f.uid === blade.uid ? { ...f, facedown: true } : f) }
    assert.ok(!boardChanges(before[side], concealed).some(c => c.counterFrom))
  }
  // The combined tally includes two separate placements. Neither card
  // accounts for the full amount.
  const target = boardChanges(before.runner, samples.view('power-and-virus-gains-follow/target')).find(c => c.uid === second.uid)!
  assert.deepEqual(target.counters, [{ kind: 'virus', amount: 2 }])
  assert.equal(target.counterFrom, undefined)
})

test('A shared socket combines parallel gains but keeps distinct receipts and never nets a spend', () => {
  const ice = { uid: '86UT8AlWwvFZes', id: 'karuna', server: 'rd' }
  const a = { uid: '4Fm3phWnDRyggb', id: 'botulus' }, b = { uid: '-zgnpsCwyWYB3F', id: 'botulus' }
  const before = samples.frame('shared-socket-combines-parallel-gains/before')
  const gained = samples.frame('shared-socket-combines-parallel-gains/gained')
  const mixed = samples.frame('shared-socket-combines-parallel-gains/mixed')
  for (const side of ['corp', 'runner'] as const) {
    const changes = continueDecision(before[side], gained[side]).filter(c => c.uid === ice.uid)
    const closed = motionTargets(changes, () => undefined)
    assert.deepEqual(closed.filter(c => c.hosted).flatMap(c => c.counters ?? []), [{ kind: 'virus', amount: 2 }])
    assert.deepEqual(changes.find(c => !c.hosted)?.counters, [{ kind: 'advancement', amount: 1 }])
    assert.equal(changes.filter(c => c.label === 'Botulus · +1 virus').length, 2)
    const both = continueDecision(gained[side], mixed[side]).filter(c => c.hosted)
    assert.deepEqual(both.map(c => c.label).sort(), ['Botulus · +1 virus', 'Botulus · −1 virus'])
    assert.ok(!motionTargets(both, () => undefined).some(c => c.counters))
    const open = motionTargets(both, uid => uid)
    assert.deepEqual(open.map(c => [c.fan, c.counters?.[0].amount]), [[a.uid, 1], [b.uid, -1]])
    const clipped = motionTargets(changes, uid => uid === a.uid ? uid : undefined)
    assert.deepEqual(clipped.filter(c => c.fan || c.hosted).map(c => [c.uid, c.counters?.[0].amount]),
      [[a.uid, 1], [ice.uid, 1]])
  }
})

test('Stored credits on each copy keep separate deltas without duplicating resource captions', () => {
  const first = { uid: 'sUaCutnJ_P4ii2', id: 'telework_contract' }
  const before = samples.frame('stored-credits-each-copy-keep/before')
  const second = { uid: '86UT8AlWwvFZes', id: 'telework_contract' }
  const after = samples.frame('stored-credits-each-copy-keep/after')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const changes = boardChanges(before[side], after[side]).filter(c => c.counters)
    assert.deepEqual(changes.find(c => c.uid === first.uid)?.counters, [{ kind: 'credit', amount: -3 }])
    assert.deepEqual(changes.find(c => c.uid === second.uid)?.counters, [{ kind: 'credit', amount: 9 }])
    assert.ok(!changes.some(c => c.label?.includes('₡ held')))
    assert.ok(!boardChanges(after[side], samples.view('stored-credits-each-copy-keep/view', index)).some(c => c.counters))
  }
})

test('Public advancement on a hidden agenda gives way to agenda counters without reporting a reset', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'project_yagi_uda', server: 'remote1' }
  const before = samples.frame('public-advancement-hidden-agenda-gives/before')
  const advanced = samples.frame('public-advancement-hidden-agenda-gives/advanced')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const advancement = boardChanges(before[side], advanced[side]).find(c => c.uid === card.uid && c.counters)
    assert.deepEqual(advancement?.counters, [{ kind: 'advancement', amount: 5 }])
    assert.equal(advancement?.label?.includes(cards[card.id].title), side === 'corp')
    const scored = boardChanges(advanced[side], samples.view('public-advancement-hidden-agenda-gives/scored', index)).find(c => c.uid === card.uid && c.counters)
    assert.deepEqual(scored?.counters, [{ kind: 'agenda', amount: 2 }])
  }
})

test('Seamless Launch identifies its target without revealing it or taking credit for an earlier advance', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'offworld_office', server: 'remote1' }
  const other = { uid: '-zgnpsCwyWYB3F', id: 'offworld_office', server: 'remote2' }
  const op = { uid: 'cMp7hLXXCBt8vO', id: 'seamless_launch' }
  const before = samples.view('seamless-launch-identifies-its-target/before')
  const paid = samples.view('seamless-launch-identifies-its-target/paid')
  assert.equal(boardChanges(before, paid).find(c => c.uid === card.uid)?.advanceFrom, 'pool')
  const after = samples.view('seamless-launch-identifies-its-target/after')
  const { targets, rows } = summarizeChanges(paid, after)
  assert.equal(targets.filter(c => c.advanceFrom).length, 1)
  assert.equal(targets.find(c => c.advanceFrom)?.uid, card.uid)
  assert.ok(!targets.some(c => c.uid === other.uid && c.counters))
  assert.ok(rows.some(r => r.advanceSource && r.label.includes(cards[op.id].title) && r.label.includes('+2')))
  assert.ok(rows.every(r => !r.label.includes(cards[card.id].title)))
  const missed = boardChanges(before, after, false).find(c => c.uid === card.uid)
  assert.deepEqual(missed?.counters, [{ kind: 'advancement', amount: 3 }])
  assert.equal(missed?.advanceFrom, undefined)
})

test('Both seats see and hear one full break even if the shortcut leaves the encounter', () => {
  const unity = { uid: '4Fm3phWnDRyggb', id: 'unity' }
  const before = samples.frame('both-seats-see-and-hear/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const previous = before[side], view = samples.view('both-seats-see-and-hear/view', index)
    assert.deepEqual(tableSounds(previous, view, boardEvents(previous, view)), [{ cue: 'break', count: 2 }])
    const changes = boardChanges(previous, view).filter(c => c.break)
    assert.deepEqual(changes.map(c => c.break?.indices), [[0, 1]])
    assert.equal(changes[0].break?.full, true)
    assert.equal(changes[0].break?.source.uid, unity.uid)
  }
})

test('One batch can deal damage, trash a different card, and refill the grip with no net count change', () => {
  const before = samples.frame('one-batch-can-deal-damage/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const after = samples.view('one-batch-can-deal-damage/after', index)
    assert.equal(before[side].runner.hand.length, after.runner.hand.length)
    const changes = boardChanges(before[side], after)
    const draw = changes.find(c => c.label === 'Draws 2 cards')
    assert.deepEqual(draw?.faces, side === 'runner' ? after.runner.hand.slice(-2) : [])
    const limit = changes.find(c => c.handLimit)
    assert.equal(limit?.label, 'Hand limit 4')
    assert.deepEqual(limit?.handLimit, { from: 5, to: 4 })
    assert.deepEqual(changes.filter(c => c.label?.startsWith('Trashed')).map(c => c.label), ['Trashed ' + cards.red_team.title])
    assert.deepEqual(boardChanges(after, samples.view('one-batch-can-deal-damage/view', index)), [])
  }
})

test('Shifting every ice position when installing innermost is distinct from swapping ice', () => {
  const first = { uid: '86UT8AlWwvFZes', id: 'karuna', server: 'rd' }
  const second = { uid: '-zgnpsCwyWYB3F', id: 'karuna', server: 'rd' }
  const before = samples.view('shifting-every-ice-position-when/before')
  const added = samples.view('shifting-every-ice-position-when/added')
  assert.ok(!boardChanges(before, added).some(c => c.uid === first.uid || c.uid === second.uid))
  const changes = boardChanges(added, samples.view('shifting-every-ice-position-when/changes'))
  assert.deepEqual(new Set(changes.filter(c => c.uid).map(c => c.uid)), new Set([first.uid, second.uid]))
})

test('Project Vacheron scores zero on theft and adds points only when its counters expire', () => {
  const agenda = { uid: 'sUaCutnJ_P4ii2', id: 'project_vacheron' }
  const before = samples.view('project-vacheron-scores-zero-theft/before')
  const stolen = samples.view('project-vacheron-scores-zero-theft/stolen')
  assert.ok(boardChanges(before, stolen).some(c => c.label === 'Steals Project Vacheron · 0 points'))
  const later = continueDecision(stolen, samples.view('project-vacheron-scores-zero-theft/later'))
  assert.ok(later.some(c => c.label === 'Project Vacheron · −4 agenda counters'))
  assert.ok(later.some(c => c.target === 'score' && c.label === '+' + cards[agenda.id].points + ' points'))
})

test('Two steals in one update attribute the entry value to each agenda, even if its value changes later', () => {
  const delayed = { uid: 'sUaCutnJ_P4ii2', id: 'project_vacheron' }
  const discounted = { uid: '86UT8AlWwvFZes', id: 'let_them_dream' }
  const before = samples.frame('two-steals-one-update-attribute/before')
  for (const [index, side] of (['corp', 'runner'] as const).entries()) {
    const after = samples.view('two-steals-one-update-attribute/after', index)
    assert.equal(after.runner.points - before[side].runner.points, 4)
    const scores = boardChanges(before[side], after).filter(c => c.target === 'score' && c.label)
    assert.deepEqual(scores.map(c => [c.award?.uid, c.label]), [
      [delayed.uid, 'Steals Project Vacheron · 0 points'],
      [discounted.uid, 'Steals Let Them Dream · +1 point'],
      [undefined, '+3 points'],
    ])
  }
})

test('Identical counter changes stay with each copy and each activation across private log lines', () => {
  const a = { uid: 'sUaCutnJ_P4ii2', id: 'leech' }, b = { uid: '86UT8AlWwvFZes', id: 'leech' }
  const before = samples.frame('identical-counter-changes-stay-with/before')
  const after = samples.frame('identical-counter-changes-stay-with/after')
  for (const viewer of ['runner', 'corp', 'omni', 'spectator'] as const) {
    const prior = before[viewer]!, view = after[viewer]!
    const first = prior.logCount! + 1
    const second = first + (viewer === 'corp' || viewer === 'omni' ? 2 : 1)
    assert.equal(view.log[first - 1], view.log[second - 1])
    const changes = boardChanges(prior, view).filter(c => c.counters)
    assert.deepEqual(changes.find(c => c.uid === a.uid)?.counters, [{ kind: 'virus', amount: 2 }])
    assert.deepEqual(changes.flatMap(c => c.parts ?? [c]).map(c => [c.uid, c.logAt, c.captioned]), [
      [a.uid, first, true], [a.uid, second + 1, true], [b.uid, second, true],
    ])
    assert.ok(!view.boardReceipts?.some(r => r.kind === 'counter' && ![a.uid, b.uid].includes(r.uid)))
  }
})

test('A bundled install, rez and advancement keep three separate caption owners', () => {
  const before = samples.frame('bundled-install-rez-and-advancement/before')
  const ice = { uid: '86UT8AlWwvFZes', id: 'pharos', server: 'hq' }
  for (const [index, viewer] of (['runner', 'corp', 'omni', 'spectator'] as const).entries()) {
    const prior = before[viewer]!, view = samples.view('bundled-install-rez-and-advancement/view', index)
    const card = boardChanges(prior, view).find(c => c.uid === ice.uid && c.label)!
    const at = prior.logCount!
    assert.deepEqual(card.parts?.map(r => r.logAt), [at + 1, at + 2, at + 3])
    assert.equal(card.parts?.[1].captioned, true)
    assert.equal(card.parts?.[2].advanceFrom, 'pool')
    assert.equal(card.parts?.[2].captioned, undefined)
    assert.equal(card.parts?.[0].captioned === true, viewer === 'runner' || viewer === 'spectator')
  }
})

test('A revealed transfer follows the exact reveal across a private line and a later unrelated draw', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'hedge_fund' }
  const before = samples.frame('revealed-transfer-follows-the-exact/before')
  for (const [index, viewer] of (['runner', 'corp', 'omni', 'spectator'] as const).entries()) {
    const prior = before[viewer]!, view = samples.view('revealed-transfer-follows-the-exact/view', index)
    const transfer = view.events!.find(r => r.kind === 'transfer' && r.revealed)!
    assert.ok(transfer.kind === 'transfer')
    const reveal = prior.logCount! + 1
    const privateView = viewer === 'corp' || viewer === 'omni'
    assert.equal(transfer.at, reveal + Number(privateView))
    assert.equal(transfer.revealAt, reveal)
    assert.equal(transfer.handUid, privateView ? card.uid : undefined)
    const hand = boardChanges(prior, view).filter(c => c.label && c.target === 'hand')
    assert.deepEqual(hand.map(c => c.logAt), [reveal, view.logCount])
    const unlinked = { ...view, events: view.events!.map(e => e === transfer ? { ...e, revealAt: undefined, revealEvent: undefined } : e) }
    const transferRow = boardChanges(prior, unlinked).find(c => c.label && c.target === 'hand')!
    assert.equal(transferRow.logAt, undefined)
    assert.equal(transferRow.standalone, 'silent transfer')
  }
})

test('A recording without board owners keeps a counter standalone even when the caption matches', () => {
  const leech = { uid: 'sUaCutnJ_P4ii2', id: 'leech' }
  const before = samples.frame('recording-without-board-owners-keeps/before')
  for (const [index, viewer] of (['runner', 'corp', 'omni', 'spectator'] as const).entries()) {
    const recorded = samples.view('recording-without-board-owners-keeps/recorded', index)
    const old = { ...recorded, receipts: undefined, boardReceipts: undefined }
    const counter = boardChanges(before[viewer]!, old).find(c => c.uid === leech.uid && c.label)!
    assert.equal(counter.standalone, 'counter')
    assert.equal(counter.logAt, undefined)
    assert.ok(!counter.captioned)
  }
})

test('Petty Cash from Archives animates the click spent and refunded even with an unchanged balance', () => {
  const before = samples.frame('petty-cash-from-archives-animates/before')
  for (const [index, seat] of (['runner', 'corp'] as const).entries()) {
    const after = samples.view('petty-cash-from-archives-animates/after', index)
    const motion = boardChanges(before[seat], after).find(change => change.clicks)?.clicks
    assert.ok(motion && motion.from === motion.to)
    assert.deepEqual(motion.effects?.map(step => step.amount), [-1, 1])
    assert.equal(boardChanges(before[seat], after, false).find(c => c.clicks), undefined)
  }
})
