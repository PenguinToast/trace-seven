import { eventNumber } from '../../engine/eventWindow.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import * as L from '../../engine/logMessages.ts'
import { addCounters } from '../../engine/cards/shared/counters.ts'
import { checkStats } from '../audit/boardAudit.ts'
import { derez } from '../../engine/cards/shared/extras.ts'
import { boardEvents } from '../../logEvents.ts'
import { tableSounds } from '../../ui/audio/table.ts'
import { motionTargets } from '../../ui/table/motionTargets.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import { add, activate, exercise, fixture, install, live, pass, run, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Using the last free unit or losing it to a lower limit fills memory only once', () => {
  const g = fixture()
  install(g, 'mayfly')
  const room = g.frame()
  install(g, 'mayfly')
  const full = g.frame()
  const keiko = install(g, 'keiko')
  const expanded = g.frame()
  const third = install(g, 'mayfly')
  const packed = g.frame()
  g.move(keiko, 'hand')
  const over = g.frame()
  g.move(third, 'discard')
  const legal = g.frame()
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
  const g = fixture(true)
  g.active = 'runner'
  const doc = live(g, 'dr_vientiane_keeling')
  doc.counters.power = 1
  install(g, 't400_memory_diamond')
  start(g)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  const even = g.frame()
  step(g, 'end-turn')
  const reduced = g.frame()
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
  const g = fixture(true)
  g.active = 'runner'
  const card = add(g, 'marrow')
  start(g)
  const before = g.frame()
  step(g, 'play', card)
  for (const side of ['corp', 'runner'] as const) {
    const change = boardChanges(before[side], g.project(side)).find(c => c.handLimit)
    assert.deepEqual(change?.handLimit, { from: 5, to: 7 })
    assert.equal(change?.label, 'Hand limit 7 · Marrow +3 · Core damage −1')
  }
})

test('After Light the Fire! leaves play the hand limit and its animation refer to the same core hit', () => {
  const g = fixture(true)
  g.active = 'runner'
  const fire = install(g, 'light_the_fire')
  install(g, 'offworld_office', 'new')
  start(g)
  const before = g.frame()
  step(g, 'ability', fire)
  for (const seat of ['corp', 'runner'] as const) {
    const now = g.project(seat)
    const hit = now.events!.find(e => e.kind === 'damage')!
    const change = boardChanges(before[seat], now).find(c => c.handLimit)!
    assert.equal(change.handLimit?.damageOrdinal, eventNumber(now, hit))
    assert.equal(change.parts?.[0].logAt, hit.at)
    const silent = { ...now, log: [], logMessages: [], logCount: 0, events: now.events!.map(e => ({ ...e, at: 0 })) }
    assert.deepEqual(boardChanges(before[seat], silent).find(c => c.handLimit)?.handLimit, change.handLimit)
    const old = boardChanges(before[seat], { ...now, statChanges: undefined }).find(c => c.handLimit)!
    assert.deepEqual(old.handLimit, { from: 5, to: 4 })
  }
})

test('Otto Campaign transfers only its final two clicks after the normal turn refresh', () => {
  const g = fixture(true)
  g.active = 'runner'
  const otto = live(g, 'otto_campaign')
  otto.counters.credit = 2
  start(g)
  for (let i = 0; i < 4; i++) step(g, 'credit')
  const before = g.frame()
  step(g, 'end-turn')
  for (const seat of ['corp', 'runner'] as const) {
    const changes = boardChanges(before[seat], g.project(seat))
    assert.ok(changes.some(c => c.target === 'turn'))
    assert.deepEqual(changes.find(c => c.clicks)?.clicks, {
      from: 3, to: 5,
      effects: [{ side: 'corp', before: 3, amount: 2, source: { uid: otto.uid, id: otto.id } }],
    })
  }
})

test('Both seats see the same mark once per turn even if they miss the intervening Corp turn', () => {
  const g = fixture()
  g.active = 'runner'
  g.flags['mark:rd'] = 1
  const marked = g.frame()
  g.runner.credits++
  const sameTurn = g.frame()
  g.turn++
  const nextTurn = g.frame()
  for (const side of ['corp', 'runner'] as const) {
    assert.ok(!boardChanges(marked[side], sameTurn[side]).some(c => c.target === 'mark'))
    const marks = boardChanges(sameTurn[side], nextTurn[side]).filter(c => c.target === 'mark')
    assert.deepEqual(marks.map(c => [c.side, c.server]), [['runner', 'rd']])
  }
})

test('Installing publicly known ice from Archives never identifies the new facedown card', () => {
  const g = fixture()
  const ice = add(g, 'karuna', 'discard')
  ice.faceup = true
  const before = g.frame()
  exercise(g.install(ice, 'hq', Infinity))
  const after = g.frame()
  const changes = boardChanges(before.runner, after.runner)
  assert.ok(changes.some(c => c.uid === ice.uid && c.label?.includes('HQ')))
  assert.ok(changes.some(c => c.target === 'discard' && c.side === 'corp'))
  assert.ok(!changes.some(c => c.label?.includes(ice.card.title)))
  assert.ok(boardChanges(before.corp, after.corp).some(c => c.label?.includes(ice.card.title)))
  assert.deepEqual(boardChanges(before.corp, after.runner), [])
  activate(g, ice)
  assert.ok(boardChanges(after.runner, g.project('runner')).some(c =>
    c.label?.includes(ice.card.title) && c.label.includes('Rezzed'),
  ))
})

test('A root design needs both a rez receipt and a public face on that copy', () => {
  const g = fixture()
  const initial = g.frame()
  const asset = install(g, 'superdeep_borehole', 'new')
  const installed = g.frame()
  activate(g, asset)
  const active = g.frame()
  exercise(derez(g, asset))
  const down = g.frame()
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
  const g = fixture()
  live(g, 'nico_campaign')
  const initial = g.frame()
  const nico = install(g, 'nico_campaign', 'new')
  const installed = g.frame()
  activate(g, nico)
  const active = g.frame()
  exercise(derez(g, nico))
  const offline = g.frame()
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
  nico.counters.credit--
  const later = boardChanges(offline.runner, g.project('runner'))
  assert.ok(!later.some(c => c.rootPower || c.label?.includes(nico.card.title)))
})

test('A hosted rez turns only the selected copy and starts with what that seat could see', () => {
  const g = fixture()
  const host = live(g, 'full_immersion_recstudio')
  const site = 'host/' + host.uid
  install(g, 'hostile_takeover', site)
  const empty = g.frame()
  const pad = install(g, 'pad_campaign', site)
  const hidden = g.frame()
  activate(g, pad)
  const shown = g.frame()
  for (const side of ['corp', 'runner'] as const) {
    const turns = boardChanges(hidden[side], shown[side]).filter(c => c.turnFrom)
    assert.deepEqual(turns.map(c => [c.uid, c.side, c.turnFrom?.uid, c.turnFrom?.id]),
      [[host.uid, 'corp', pad.uid, side === 'corp' ? pad.id : undefined]])
    assert.ok(!boardChanges(empty[side], shown[side]).some(c => c.turnFrom))
  }
})

test('Leech weakens the ice once, while a pump and the end of the encounter keep their own feedback', () => {
  const g = fixture(true)
  g.active = 'runner'
  const ice = live(g, 'palisade')
  const tool = install(g, 'marjanah')
  const leech = install(g, 'leech')
  leech.counters.virus = 1
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === ice.server)!.key)
  const encounter = g.frame()
  step(g, 'ability', leech)
  const weakened = g.frame()
  g.apply('runner', weakened.runner.actions.find(a => a.card === tool.uid && a.dynamic === 'pump')!.key)
  const pumped = g.frame()
  g.apply('runner', pumped.runner.actions.find(a => a.card === tool.uid && a.dynamic === 'auto-pump-and-break')!.key)
  const passed = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    const rolls = (a: typeof encounter, b: typeof encounter) =>
      boardChanges(a[side], b[side]).filter(c => c.strength).map(c => [c.uid, c.strength])
    assert.deepEqual(rolls(encounter, weakened), [[ice.uid, { from: 4, to: 3 }]])
    assert.deepEqual(rolls(weakened, pumped), [])
    assert.deepEqual(rolls(pumped, passed), [])
  }
})

test('Hush removes all four gained instructions, including a broken one, and renumbers the printed one', () => {
  const g = fixture(true)
  g.active = 'runner'
  const ice = live(g, 'envelopment', 'rd')
  const tutor = install(g, 'self_modifying_code')
  const vandal = install(g, 'slap_vandal')
  const hush = add(g, 'hush', 'deck')
  g.runner.credits = 12
  start(g)
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
  const liveRows = g.frame()
  step(g, 'ability', vandal)
  g.apply('runner', g.project('runner').actions.find(a => a.subIndex === 0)!.key)
  const broken = g.frame()
  step(g, 'ability', tutor)
  const choosing = g.frame()
  step(g, 'select', hush)
  for (const side of ['runner', 'corp'] as const) {
    assert.ok(!boardChanges(liveRows[side], broken[side]).some(c => c.subroutines))
    const edit = boardChanges(choosing[side], g.project(side)).find(c => c.uid === ice.uid)?.subroutines
    assert.ok(edit)
    assert.deepEqual(edit.source, L.card(hush))
    assert.equal(edit.repeated, 'End the run.')
    assert.deepEqual(edit.removed.map(r => r.index), [0, 1, 2, 3])
    assert.deepEqual(edit.shifted, [0])
    assert.deepEqual(edit.incoming, [])

    // An older replay knows which card is now hosted, but has no
    // destination receipt or instruction source. Keep both changes.
    const view = g.project(side)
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
  for (const bankhar of [false, true]) {
    const g = fixture(true)
    g.active = 'runner'
    live(g, 'palisade', 'rd')
    if (bankhar) install(g, 'tsakhia_bankhar_gantulga')
    install(g, 'stick_and_poke')
    install(g, 'cleaver')
    step(g, 'keep')
    step(g, 'keep')
    if (bankhar) g.apply('runner', g.project('runner').actions.find(a => a.mode === 'rd')!.key)
    const start = g.frame()
    g.apply('runner', start.runner.actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    const encounter = g.frame()
    step(g, 'continue')
    for (const side of ['runner', 'corp'] as const) {
      const edit = boardChanges(start[side], encounter[side]).find(c => c.subroutines)?.subroutines
      assert.deepEqual(edit?.incoming, bankhar ? [0, 1] : [0])
      assert.deepEqual(edit.shifted, bankhar ? [] : [1])
      assert.equal(edit.caption, bankhar ? '+1 subroutine · 1 changed' : '+1 subroutine')
      assert.ok(!boardChanges(encounter[side], g.project(side)).some(c => c.subroutines))
    }
  }
})

test('Advancing Pharos can change both its strength and its counters, but only while rezzed', () => {
  const g = fixture()
  const ice = install(g, 'pharos', 'rd')
  ice.counters.advancement = 2
  const facedown = g.frame()
  activate(g, ice)
  const active = g.frame()
  ice.counters.advancement++
  const stronger = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    const change = boardChanges(active[side], stronger[side]).find(c => c.uid === ice.uid)
    assert.deepEqual(change?.strength, { from: 5, to: 10 })
    assert.deepEqual(change?.counters, [{ kind: 'advancement', amount: 1 }])
    assert.ok(!boardChanges(facedown[side], stronger[side]).some(c => c.strength))
  }
})

test('A consecutive advancement animates the recorded values. A gap changes the animation but never the receipt', () => {
  const g = fixture(true)
  const ice = live(g, 'pharos', 'rd')
  ice.counters.advancement = 2
  start(g)
  const prior = g.project('runner')
  const before = structuredClone(prior)
  const stale = before.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
  stale.strength = 3
  stale.counters!.advancement = 1
  step(g, 'advance', ice)
  const after = g.project('runner')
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
  const g = fixture()
  const program = install(g, 'conduit')
  const before = g.project('runner')
  addCounters(g, program, 'virus', 1)
  addCounters(g, program, 'virus', -1)
  const after = g.project('runner')
  const result = boardChanges(before, after).find(c => c.uid === program.uid)!
  assert.equal(result.counters, undefined)
  assert.deepEqual(result.parts?.map(c => [c.logAt, c.label]), [
    [before.logCount! + 1, 'Conduit · +1 virus'],
    [before.logCount! + 2, 'Conduit · −1 virus'],
  ])
})

test('An unrelated counter on the same copy cannot own a strength change or an equal change in subroutines', () => {
  const g = fixture()
  const ice = live(g, 'pharos', 'rd')
  ice.counters.virus = 1
  const before = g.project('runner')
  addCounters(g, ice, 'virus', -1)
  const after = structuredClone(g.project('runner'))
  const face = after.servers.flatMap(s => s.ice).find(f => f.uid === ice.uid)!
  face.strength = face.strength! + 1
  face.subs!.pop()
  const rows = summarizeChanges(before, after).rows
  assert.ok(rows.some(r => r.logAt === after.logCount))
  for (const reason of ['strength modifier', 'subroutine changes'])
    assert.ok(rows.some(r => r.standalone === reason && r.logAt === undefined))
})

test('Returns explain each pile gain once, with the previous ice face private to the Corp', () => {
  const g = fixture()
  const ice = install(g, 'karuna', 'rd')
  const program = install(g, 'conduit')
  const before = g.frame()
  g.move(ice, 'hand')
  g.move(program, 'deck')
  const after = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    const changes = boardChanges(before[side], after[side])
    const piles = changes.filter(c => (c.target === 'hand' || c.target === 'deck') && c.label)
    assert.deepEqual(piles.map(c => c.compactLabel), [
      (side === 'corp' ? ice.card.title : 'Unrezzed ice') + ' → HQ',
      'Conduit → Stack',
    ])
    assert.equal(piles[0].label?.includes(ice.card.title), side === 'corp')
  }
})

test('A simultaneous derez names each public ice without identifying later changes to facedown cards', () => {
  const g = fixture()
  const ice = [live(g, 'palisade', 'hq'), live(g, 'karuna', 'hq')]
  const before = g.frame()
  for (const p of ice) exercise(derez(g, p))
  const after = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    const changes = boardChanges(before[side], after[side])
    for (const p of ice) assert.ok(changes.some(c => c.uid === p.uid && c.label === p.card.title + ' · Derezzed'))
  }
  ice[0].counters.virus = 1
  const later = boardChanges(after.runner, g.project('runner')).find(c => c.uid === ice[0].uid)
  assert.equal(later?.label, 'Ice · HQ · +1 virus')
})

test('Virus spending on Botulus pulses its socket, separately from the ice', () => {
  const g = fixture()
  const ice = live(g, 'karuna', 'rd')
  const botulus = install(g, 'botulus')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  const before = g.frame()
  botulus.counters.virus--
  exercise(g.breakSubs(botulus, 1, true))
  for (const side of ['corp', 'runner'] as const) {
    const changes = boardChanges(before[side], g.project(side))
    assert.ok(changes.some(c => c.side === 'runner' && c.uid === ice.uid && c.label === 'Botulus · −1 virus'))
    assert.deepEqual(changes.filter(c => c.uid === ice.uid && c.counters).map(c => [c.hosted, c.counters]),
      [[botulus.uid, [{ kind: 'virus', amount: -1 }]]])
    assert.ok(changes.some(c => c.label === 'Broke #1 · 1 live · Botulus → Karunā'))
  }
})

test('Power and virus gains follow the recorded card to the exact copy, never a coincident change', () => {
  const g = fixture()
  const chip = install(g, 'friday_chip'), first = install(g, 'leech'), second = install(g, 'leech')
  const orca = install(g, 'orca'), blade = install(g, 'airbladex_jsrf_ed')
  chip.counters.virus = 2
  start(g)
  const before = g.frame()
  addCounters(g, chip, 'virus', -1)
  addCounters(g, first, 'virus')
  addCounters(g, second, 'virus', 1, chip)
  addCounters(g, blade, 'power', 1, orca)
  for (const side of ['corp', 'runner'] as const) {
    const after = g.project(side)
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
  addCounters(g, second, 'virus')
  const target = boardChanges(before.runner, g.project('runner')).find(c => c.uid === second.uid)!
  assert.deepEqual(target.counters, [{ kind: 'virus', amount: 2 }])
  assert.equal(target.counterFrom, undefined)
})

test('A shared socket combines parallel gains but keeps distinct receipts and never nets a spend', () => {
  const g = fixture()
  const ice = live(g, 'karuna', 'rd')
  const a = install(g, 'botulus'), b = install(g, 'botulus')
  const before = g.frame()
  a.counters.virus++
  b.counters.virus++
  ice.counters.advancement = 1
  const gained = g.frame()
  a.counters.virus++
  b.counters.virus--
  const mixed = g.frame()
  for (const side of ['corp', 'runner'] as const) {
    const changes = boardChanges(before[side], gained[side]).filter(c => c.uid === ice.uid)
    const closed = motionTargets(changes, () => undefined)
    assert.deepEqual(closed.filter(c => c.hosted).flatMap(c => c.counters ?? []), [{ kind: 'virus', amount: 2 }])
    assert.deepEqual(changes.find(c => !c.hosted)?.counters, [{ kind: 'advancement', amount: 1 }])
    assert.equal(changes.filter(c => c.label === 'Botulus · +1 virus').length, 2)
    const both = boardChanges(gained[side], mixed[side]).filter(c => c.hosted)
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
  const g = fixture()
  const first = install(g, 'telework_contract')
  const before = g.frame()
  g.store(first, -3)
  const second = install(g, 'telework_contract')
  const after = g.frame()
  exercise(g.trash(first))
  for (const side of ['corp', 'runner'] as const) {
    const changes = boardChanges(before[side], after[side]).filter(c => c.counters)
    assert.deepEqual(changes.find(c => c.uid === first.uid)?.counters, [{ kind: 'credit', amount: -3 }])
    assert.deepEqual(changes.find(c => c.uid === second.uid)?.counters, [{ kind: 'credit', amount: 9 }])
    assert.ok(!changes.some(c => c.label?.includes('₡ held')))
    assert.ok(!boardChanges(after[side], g.project(side)).some(c => c.counters))
  }
})

test('Public advancement on a hidden agenda gives way to agenda counters without reporting a reset', () => {
  const g = fixture()
  const card = install(g, 'project_yagi_uda', 'new')
  const before = g.frame()
  card.counters.advancement = 5
  const advanced = g.frame()
  exercise(g.agenda(card, 'corp'))
  for (const side of ['corp', 'runner'] as const) {
    const advancement = boardChanges(before[side], advanced[side]).find(c => c.uid === card.uid && c.counters)
    assert.deepEqual(advancement?.counters, [{ kind: 'advancement', amount: 5 }])
    assert.equal(advancement?.label?.includes(card.card.title), side === 'corp')
    const scored = boardChanges(advanced[side], g.project(side)).find(c => c.uid === card.uid && c.counters)
    assert.deepEqual(scored?.counters, [{ kind: 'agenda', amount: 2 }])
  }
})

test('Seamless Launch identifies its target without revealing it or taking credit for an earlier advance', () => {
  const g = fixture()
  const card = install(g, 'offworld_office', 'new')
  const other = install(g, 'offworld_office', 'new')
  const op = add(g, 'seamless_launch')
  start(g)
  const before = g.project('runner')
  step(g, 'advance', card)
  const paid = g.project('runner')
  assert.equal(boardChanges(before, paid).find(c => c.uid === card.uid)?.advanceFrom, 'pool')
  step(g, 'play', op)
  step(g, 'select', card)
  const after = g.project('runner')
  const { targets, rows } = summarizeChanges(paid, after)
  assert.equal(targets.filter(c => c.advanceFrom).length, 1)
  assert.equal(targets.find(c => c.advanceFrom)?.uid, card.uid)
  assert.ok(!targets.some(c => c.uid === other.uid && c.counters))
  assert.ok(rows.some(r => r.advanceSource && r.label.includes(op.card.title) && r.label.includes('+2')))
  assert.ok(rows.every(r => !r.label.includes(card.card.title)))
  const missed = boardChanges(before, after, false).find(c => c.uid === card.uid)
  assert.deepEqual(missed?.counters, [{ kind: 'advancement', amount: 3 }])
  assert.equal(missed?.advanceFrom, undefined)
})

test('Both seats see and hear one full break even if the shortcut leaves the encounter', () => {
  const g = fixture()
  const ice = live(g, 'whitespace', 'rd')
  const unity = install(g, 'unity')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  const before = g.frame()
  exercise(g.breakSubs(unity, 1, true))
  exercise(g.breakSubs(unity, 1, true))
  r.subs = []
  r.ice = undefined
  for (const side of ['corp', 'runner'] as const) {
    const previous = before[side], view = g.project(side)
    assert.deepEqual(tableSounds(previous, view, boardEvents(previous, view)), [{ cue: 'break', count: 2 }])
    const changes = boardChanges(previous, view).filter(c => c.break)
    assert.deepEqual(changes.map(c => c.break?.indices), [[0, 1]])
    assert.equal(changes[0].break?.full, true)
    assert.equal(changes[0].break?.source.uid, unity.uid)
  }
})

test('One batch can deal damage, trash a different card, and refill the grip with no net count change', () => {
  const g = fixture()
  const before = g.frame()
  exercise(g.damage(1, 'core'))
  const extra = g.runner.hand[0]
  exercise(g.trash(extra))
  exercise(g.draw('runner', 2))
  for (const side of ['corp', 'runner'] as const) {
    const after = g.project(side)
    assert.equal(before[side].runner.hand.length, after.runner.hand.length)
    const changes = boardChanges(before[side], after)
    const draw = changes.find(c => c.label === 'Draws 2 cards')
    assert.deepEqual(draw?.faces, side === 'runner' ? after.runner.hand.slice(-2) : [])
    const limit = changes.find(c => c.handLimit)
    assert.equal(limit?.label, 'Hand limit 4')
    assert.deepEqual(limit?.handLimit, { from: 5, to: 4 })
    assert.deepEqual(changes.filter(c => c.label?.startsWith('Trashed')).map(c => c.label), ['Trashed ' + extra.card.title])
    assert.deepEqual(boardChanges(after, g.project(side)), [])
  }
})

test('Shifting every ice position when installing innermost is distinct from swapping ice', () => {
  const g = fixture()
  const first = install(g, 'karuna', 'rd')
  const second = install(g, 'karuna', 'rd')
  const before = g.project('runner')
  const inner = add(g, 'karuna')
  exercise(g.install(inner, 'rd', Infinity, 0), pass)
  const added = g.project('runner')
  assert.ok(!boardChanges(before, added).some(c => c.uid === first.uid || c.uid === second.uid))
  const site = g.servers.find(s => s.id === 'rd')!
  site.ice.splice(1, 2, second, first)
  const changes = boardChanges(added, g.project('runner'))
  assert.deepEqual(new Set(changes.filter(c => c.uid).map(c => c.uid)), new Set([first.uid, second.uid]))
})

test('Project Vacheron scores zero on theft and adds points only when its counters expire', () => {
  const g = fixture()
  const agenda = add(g, 'project_vacheron')
  const before = g.project('runner')
  exercise(g.agenda(agenda, 'runner'))
  const stolen = g.project('runner')
  assert.ok(boardChanges(before, stolen).some(c => c.label === 'Steals Project Vacheron · 0 points'))
  g.active = 'runner'
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  g.check()
  const later = boardChanges(stolen, g.project('runner'))
  assert.ok(later.some(c => c.label === 'Project Vacheron · −4 agenda counters'))
  assert.ok(later.some(c => c.target === 'score' && c.label === '+' + agenda.card.points + ' points'))
})

test('Two steals in one update attribute the entry value to each agenda, even if its value changes later', () => {
  const g = fixture()
  const delayed = add(g, 'project_vacheron')
  const discounted = add(g, 'let_them_dream')
  const before = g.frame()
  exercise(g.agenda(delayed, 'runner'))
  exercise(g.agenda(discounted, 'runner'))
  g.active = 'runner'
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  g.check()
  for (const side of ['corp', 'runner'] as const) {
    const after = g.project(side)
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
  const g = fixture(true)
  const a = install(g, 'leech'), b = install(g, 'leech')
  const before = g.frame()
  addCounters(g, a, 'virus')
  g.logSelection('corp', L.corp(L.msg('R&D')))
  addCounters(g, b, 'virus')
  addCounters(g, a, 'virus')
  const after = g.frame()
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
  const g = fixture(true)
  const before = g.frame()
  const ice = install(g, 'pharos', 'hq')
  activate(g, ice)
  g.placeAdvancement(ice, 1, 'pool')
  for (const viewer of ['runner', 'corp', 'omni', 'spectator'] as const) {
    const prior = before[viewer]!, view = g.project(viewer)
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
  const g = fixture(true)
  const card = add(g, 'hedge_fund', 'deck')
  const before = g.frame()
  g.revealCards('corp', [card])
  g.logSelection('corp', L.corp(L.msg('HQ')))
  g.move(card, 'hand')
  exercise(g.draw('corp', 1))
  for (const viewer of ['runner', 'corp', 'omni', 'spectator'] as const) {
    const prior = before[viewer]!, view = g.project(viewer)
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
  const g = fixture(true)
  const leech = install(g, 'leech')
  const before = g.frame()
  addCounters(g, leech, 'virus')
  for (const viewer of ['runner', 'corp', 'omni', 'spectator'] as const) {
    const recorded = g.project(viewer)
    const old = { ...recorded, receipts: undefined, boardReceipts: undefined }
    const counter = boardChanges(before[viewer]!, old).find(c => c.uid === leech.uid && c.label)!
    assert.equal(counter.standalone, 'counter')
    assert.equal(counter.logAt, undefined)
    assert.ok(!counter.captioned)
  }
})

test('Petty Cash from Archives animates the click spent and refunded even with an unchanged balance', () => {
  const g = fixture(true)
  const cash = add(g, 'petty_cash', 'discard')
  cash.faceup = true
  start(g)
  const before = g.frame()
  step(g, 'play', cash)
  for (const seat of ['runner', 'corp'] as const) {
    const after = g.project(seat)
    const motion = boardChanges(before[seat], after).find(change => change.clicks)?.clicks
    assert.ok(motion && motion.from === motion.to)
    assert.deepEqual(motion.effects?.map(step => step.amount), [-1, 1])
    assert.equal(boardChanges(before[seat], after, false).find(c => c.clicks), undefined)
  }
})
