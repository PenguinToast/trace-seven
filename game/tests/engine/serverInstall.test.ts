import { reopen, save } from './restore.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidInstall, type Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import { moveGrid } from '../../engine/cards/shared/resources.ts'
import { add, exercise, fixture, identity, install, live, pass, start, step } from '../rulings/corpRulingsHelpers.ts'

function destination(g: Match, card?: Piece, server = 'rd') {
  const a = g.project('corp').actions.find((a) => a.server === server && (!card || a.card === card.uid))
  assert.ok(a)
  return a
}

function layered() {
  const g = fixture()
  const inner = install(g, 'palisade', 'rd')
  const hosted = install(g, 'saci')
  const middle = install(g, 'whitespace', 'rd')
  const outer = install(g, 'palisade', 'rd')
  const incoming = add(g, 'ping')
  g.corp.credits = 2
  start(g)
  return { g, inner, middle, outer, hosted, incoming }
}

test('Facedown installs keep the link between HQ and the installed card private, even after a later rez', () => {
  for (const zone of ['hand', 'discard', 'deck'] as const) {
    const g = fixture(true)
    const ice = add(g, 'palisade', zone)
    if (zone === 'discard') ice.faceup = true
    const old = ice.uid
    exercise(g.install(ice, 'rd', Infinity))
    exercise(g.rez(ice, Infinity))
    assert.notEqual(ice.uid, old)
    for (const side of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const view = g.project(side)
      const full = side === 'corp' || side === 'omni'
      const event = view.events!.filter(e => e.kind === 'install').at(-1)!
      assert.equal(view.log.at(event.at - view.logCount! - 1), 'Corp installs ice protecting R&D')
      assert.equal(event.uid, ice.uid)
      assert.equal(event.zone, zone)
      assert.equal(event.id, full ? ice.id : undefined)
      assert.equal(event.handUid, full && zone === 'hand' ? old : undefined)
    }
  }
})

test('Reprise returns the exact ice slot, keeping unrezzed ice and its new HQ handle private', () => {
  for (const rezzed of [false, true]) {
    const g = fixture(true)
    g.active = 'runner'
    g.flags.steal = 1
    const ice = (rezzed ? live : install)(g, 'palisade', 'hq')
    const uid = ice.uid
    exercise(g.operation(add(g, 'reprise'), 0), pass)
    assert.equal(ice.zone, 'hand')
    assert.notEqual(ice.uid, uid)
    for (const seat of ['runner', 'spectator', 'corp', 'omni'] as const) {
      const { events, log } = g.project(seat)
      const owner = seat === 'corp' || seat === 'omni'
      const returned = events!.filter(e => e.kind === 'return')
      assert.equal(returned.length, 1)
      const [event] = returned
      assert.equal(event.source, 'reprise')
      assert.equal(event.uid, uid)
      assert.equal(event.destination, 'hand')
      assert.equal(event.id, rezzed || owner ? 'palisade' : undefined)
      assert.equal(event.handUid, owner ? ice.uid : undefined)
      assert.deepEqual(log.filter(line => line.includes('returned')), [
        rezzed || owner ? 'Reprise returned Palisade to HQ' : 'Reprise returned unrezzed ice to HQ',
      ])
    }
  }
})

test('Access remembers a facedown copy through a public move and resume, but never through HQ or a rewind', () => {
  const g = fixture(true)
  const a = install(g, 'la_costa_grid', 'new')
  const b = install(g, 'la_costa_grid', 'new')
  const before = save(g)
  const slot = (game: Match, p: Piece) => game.project('runner').servers.flatMap(s => s.root).find(f => f.uid === p.uid)
  exercise(g.access(a), d => d.options.findIndex(o => o.access === 'leave'))
  assert.deepEqual(slot(g, a), { uid: a.uid, seenId: a.id })
  assert.deepEqual(slot(g, b), { uid: b.uid })
  assert.equal(g.project('spectator').servers.flatMap(s => s.root).find(f => f.uid === a.uid)?.seenId, undefined)
  assert.deepEqual(slot(before(), a), { uid: a.uid })
  exercise(moveGrid(g, a, 'hq'))
  assert.deepEqual(slot(reopen(g), a), { uid: a.uid, seenId: a.id })
  exercise(g.uninstall(a, 'hand'))
  assert.ok(g.project('runner').corp.hand.every(f => !f.id && !f.seenId))
  exercise(g.install(a, 'new'))
  assert.deepEqual(slot(g, a), { uid: a.uid })
})

test('A swap gives the Runner a new slot without identifying the incoming copy or private choice of pile', () => {
  const g = fixture()
  const ice = install(g, 'karuna', 'hq')
  const next = add(g, 'palisade')
  const old = next.uid
  const slot = ice.uid
  g.revealCards('corp', [ice])
  g.revealCards('corp', [next])
  exercise(g.swapCorpCard(ice, next))
  const { corp, runner } = g.frame()
  assert.deepEqual(runner.servers.find(s => s.id === 'hq')!.ice, [{ uid: next.uid }])
  const returned = corp.events!.find(e => e.kind === 'return')
  assert.equal(returned?.uid, slot)
  assert.equal(returned?.handUid, ice.uid)
  assert.ok(returned?.offset)
  assert.ok(!runner.events!.some(e => e.kind === 'return'))
  assert.ok(corp.boardReceipts?.some(e => e.kind === 'move' && e.uid === slot))
  assert.ok(!runner.boardReceipts?.some(e => 'uid' in e && [old, slot, ice.uid].includes(e.uid)))
  const owner = corp.events!.filter(e => e.kind === 'install').at(-1)!
  assert.equal(owner.zone, 'hand')
  assert.equal(owner.handUid, old)
  assert.equal(owner.id, next.id)
  const other = runner.events!.filter(e => e.kind === 'install').at(-1)!
  assert.equal(other.uid, next.uid)
  assert.equal(other.handUid, undefined)
  assert.equal(other.id, undefined)
  assert.equal(other.zone, undefined)
})

test('A Runner install keeps its origin across a host choice without linking a grip slot for the Corp', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'rd')
  const program = add(g, 'botulus')
  const grip = program.uid
  exercise(g.install(program, undefined, Infinity), d => d.options.findIndex(o => o.card === ice.uid))
  assert.equal(program.host, ice)
  for (const side of ['corp', 'runner'] as const) {
    const event = g.project(side).events!.filter(e => e.kind === 'install').at(-1)!
    assert.equal(event.uid, program.uid)
    assert.equal(event.id, program.id)
    assert.equal(event.zone, 'hand')
    assert.equal(event.handUid, side === 'runner' ? grip : undefined)
  }
})

test('planning an ice install trashes the same copies in one batch as manual selection, including hosted cards', () => {
  const manual = layered()
  const { g, incoming, inner, middle, outer, hosted } = layered()
  const a = destination(g, incoming)
  assert.deepEqual(a.serverInstall, { server: 'rd', zone: 'ice', cost: 3, minimum: 1 })
  assert.equal(destination(g, incoming, 'hq').serverInstall, undefined)
  assert.deepEqual(g.project('runner').actions, [])
  const restored = reopen(g)
  const trashInstalled = [outer.uid, inner.uid]
  for (const game of [g, restored]) game.apply('corp', a.key, { trashInstalled })
  assert.deepEqual(restored.frame(), g.frame())
  assert.deepEqual(g.servers.find((s) => s.id === 'rd')!.ice, [middle, incoming])
  assert.equal(hosted.zone, 'discard')
  assert.equal(hosted.marks.byGame, 1)
  assert.equal(inner.marks.trashBatch, outer.marks.trashBatch)
  assert.equal(inner.marks.trashBatch, hosted.marks.trashBatch)
  assert.equal(g.corp.credits, 1)

  const old = manual.g
  old.apply('corp', destination(old, manual.incoming).key)
  const prompt = old.frame()
  assert.match(prompt.corp.prompt!, /afford/)
  step(old, 'select', manual.outer)
  step(old, 'select', manual.inner)
  step(old, 'choice')
  for (const side of ['corp', 'runner'] as const) {
    const { actions: _plannedMenu, clickChanges, ...plannedBoard } = g.project(side)
    const { actions: _oldMenu, clickChanges: later, ...oldBoard } = old.project(side)
    // Both paths spend the click when the install starts.
    assert.deepEqual(clickChanges, prompt[side].clickChanges)
    assert.equal(later, undefined)
    assert.deepEqual(plannedBoard, oldBoard)
  }
  assert.deepEqual(g.menu(), old.menu())
})

test('invalid or unaffordable ice plans leave the action, click, and board intact', () => {
  const g = fixture()
  const inner = install(g, 'palisade', 'rd')
  install(g, 'palisade', 'rd')
  const elsewhere = install(g, 'ping', 'hq')
  const upgrade = install(g, 'anoetic_void', 'rd')
  const incoming = add(g, 'whitespace')
  g.corp.credits = 1
  start(g)
  const before = g.frame()
  const a = destination(g, incoming)
  a.serverInstall!.minimum = 0 // A projected quote cannot change the live menu.
  for (const uids of [[], [elsewhere.uid], [upgrade.uid], [incoming.uid], [inner.uid, inner.uid], ['missing']])
    assert.throws(() => g.apply('corp', a.key, { trashInstalled: uids }), InvalidInstall)
  assert.throws(() => g.apply('runner', a.key, { trashInstalled: [inner.uid] }))
  assert.throws(() => g.apply('corp', 'concede', { trashInstalled: [inner.uid] }))
  assert.throws(() => g.apply('corp', before.corp.actions.find((o) => o.kind === 'credit')!.key, { trashInstalled: [] }))
  assert.throws(() => g.apply('corp', destination(g, incoming, 'new').key, { trashInstalled: [] }))
  assert.deepEqual(g.frame(), before)
  g.apply('corp', a.key, { trashInstalled: [inner.uid] })
  assert.equal(g.corp.credits, 0)
  assert.equal(g.corp.clicks, before.corp.corp.clicks - 1)
  assert.equal(elsewhere.zone, 'installed')
  assert.equal(upgrade.zone, 'installed')
  assert.throws(() => g.apply('corp', a.key, { trashInstalled: [inner.uid] }), /stale/)
})

test('keep-all includes Cybersand credits, preserves manual funding, and expires before the next installation', () => {
  const g = fixture()
  install(g, 'palisade', 'rd')
  install(g, 'ping', 'rd')
  const bank = live(g, 'cybersand_harvester')
  bank.counters.credit = 2
  g.corp.credits = 1
  const incoming = add(g, 'whitespace')
  const next = add(g, 'ping')
  start(g)
  g.apply('corp', 'stop/payment/always')
  const a = destination(g, incoming)
  assert.deepEqual(a.serverInstall, { server: 'rd', zone: 'ice', cost: 2, minimum: 0 })
  g.apply('corp', a.key, { trashInstalled: [] })
  const payment = g.project('corp')
  assert.match(payment.prompt!, /How many from Cybersand Harvester/)
  g.apply('corp', payment.actions.find((o) => o.mode === 1)!.key)
  assert.equal(bank.counters.credit, 1)
  assert.equal(g.corp.credits, 0)
  const b = destination(g, next)
  assert.equal(b.serverInstall?.minimum, 2)
  g.apply('corp', b.key)
  assert.match(g.project('corp').prompt!, /afford/)
})

test('Secure and Protect quotes its discount on the occupied destination only', () => {
  const g = fixture()
  for (let i = 0; i < 4; i++) install(g, 'ping', 'rd')
  const op = add(g, 'secure_and_protect')
  start(g)
  const incoming = add(g, 'palisade', 'deck')
  step(g, 'play', op)
  step(g, 'select', incoming)
  const a = destination(g)
  assert.deepEqual(a.serverInstall, { server: 'rd', zone: 'ice', cost: 1, minimum: 0 })
  const pool = g.corp.credits
  const manual = reopen(g)
  manual.apply('corp', destination(manual).key)
  const resumed = reopen(manual)
  resumed.apply('corp', resumed.project('corp').actions.find(o => o.mode === 'decline')!.key)
  g.apply('corp', a.key, { trashInstalled: [] })
  assert.equal(g.corp.credits, pool - 1)
  assert.equal(incoming.zone, 'installed')
  for (const game of [g, resumed])
    assert.deepEqual(game.project('runner').servers.find(s => s.id === 'rd')!.ice.at(-1), { uid: incoming.uid, seenId: incoming.id })
})

test('Reanimation Protocol still asks how to split the discount after the selected ice leaves', () => {
  const g = fixture()
  install(g, 'ping', 'rd')
  const clear = install(g, 'whitespace', 'rd')
  const op = add(g, 'reanimation_protocol')
  const incoming = add(g, 'palisade', 'discard')
  start(g)
  g.apply('corp', 'stop/payment/always')
  step(g, 'play', op)
  const a = destination(g)
  assert.deepEqual(a.serverInstall, { server: 'rd', zone: 'ice', minimum: 0 })
  const pool = g.corp.credits
  g.apply('corp', a.key, { trashInstalled: [clear.uid] })
  assert.equal(clear.zone, 'discard')
  const split = g.project('corp')
  assert.match(split.prompt!, /Divide the install and rez discount/)
  g.apply('corp', split.actions.find((o) => o.label.startsWith('0 off install'))!.key)
  assert.equal(g.corp.credits, pool - 1)
  assert.equal(incoming.rezzed, true)
})

test('a region replaces only the old region and can trash other root cards in that same instruction', () => {
  const g = fixture()
  const asset = install(g, 'nico_campaign', 'new')
  const server = asset.server!
  const old = install(g, 'la_costa_grid', server)
  const guard = install(g, 'ping', server)
  const next = add(g, 'tranquility_home_grid')
  start(g)
  const a = destination(g, next, server)
  assert.deepEqual(a.serverInstall, { server, zone: 'root', required: [old.uid], minimum: 0, cost: 0 })
  assert.deepEqual(a.replaces, [old.card.title])
  const before = g.frame()
  a.serverInstall!.required!.length = 0
  for (const selection of [[], [asset.uid], [old.uid, guard.uid], [old.uid, old.uid]]) {
    assert.throws(() => g.apply('corp', a.key, { trashInstalled: selection }), InvalidInstall)
    assert.deepEqual(g.frame(), before)
  }
  g.apply('corp', a.key, { trashInstalled: [asset.uid, old.uid] })
  const remote = g.servers.find((s) => s.id === server)!
  assert.deepEqual(remote.root, [next])
  assert.deepEqual(remote.ice, [guard])
  assert.equal(old.marks.trashBatch, asset.marks.trashBatch)
  assert.deepEqual(g.corp.discard, [old, asset]) // mandatory first, as in the manual flow
})

test('A Teia offers a separate plan for the other remote, retaining its upgrade when replacing an agenda', () => {
  const g = fixture()
  const first = install(g, 'offworld_office', 'new')
  const second = install(g, 'offworld_office', 'new')
  const upgrade = install(g, 'la_costa_grid', second.server)
  identity(g, 'a_teia_ip_recovery')
  const incoming = add(g, 'anoetic_void')
  const followup = add(g, 'nico_campaign')
  const ice = add(g, 'ping')
  start(g)
  const initial = destination(g, incoming, first.server)
  assert.deepEqual(initial.serverInstall, { server: first.server, zone: 'root', cost: 0, minimum: 0 })
  g.apply('corp', initial.key, { trashInstalled: [] })
  const emptyBank = g.project('corp').actions.find((o) => o.card === ice.uid)!
  assert.equal(emptyBank.fixedServer, second.server)
  assert.equal(emptyBank.serverInstall, undefined)
  const other = g.project('corp').actions.find((o) => o.card === followup.uid)!
  assert.equal(other.kind, 'select')
  assert.equal(other.fixedServer, second.server)
  assert.deepEqual(other.serverInstall, {
    server: second.server, zone: 'root', cost: 0, minimum: 0, required: [second.uid],
  })
  g.apply('corp', other.key, { trashInstalled: [second.uid] })
  assert.equal(followup.server, upgrade.server)
  assert.equal(followup.marks.noScore, g.serial)
  assert.equal(first.zone, 'installed')
  assert.equal(upgrade.zone, 'installed')
  assert.equal(second.zone, 'discard')
})

function encounterBran() {
  const g = fixture()
  const inner = install(g, 'ping', 'rd')
  const bran = live(g, 'bran_1_0', 'rd')
  const next = add(g, 'diviner', 'discard')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.actingSeat === 'corp') step(g, 'select')
  g.apply('runner', g.project('runner').actions.find((a) => a.kind === 'run' && a.server === 'rd')!.key)
  step(g, 'continue')
  const choice = g.project('corp').actions.find((a) => a.card === next.uid)!
  assert.deepEqual(choice.serverInstall, { server: 'rd', zone: 'ice', minimum: 0, cost: 0, inwardFrom: bran.uid })
  return { g, inner, bran, next, choice }
}

test('keeping every layer with Brân installs inward from it and lets its next subroutine end the run', () => {
  const { g, inner, bran, next, choice } = encounterBran()
  const credits = g.corp.credits
  g.apply('corp', choice.key, { trashInstalled: [] })
  assert.deepEqual(g.servers.find((s) => s.id === 'rd')!.ice, [inner, next, bran])
  assert.equal(g.corp.credits, credits)
  assert.equal(g.run, undefined)
})

test('Brân can clear itself and an inner layer during its free inward install without firing remaining subs', () => {
  const { g, inner, bran, next, choice } = encounterBran()
  const waiting = g.project('runner').cascades![0]
  const privateUid = next.uid
  g.apply('corp', choice.key, { trashInstalled: [bran.uid, inner.uid] })
  const ended = g.project('runner').cascades![0]
  assert.equal(ended.seq, waiting.seq)
  assert.deepEqual(ended.ice, waiting.ice)
  assert.deepEqual(ended.rows.map(r => r.status), ['fired', 'skipped', 'skipped'])
  const feedback = JSON.stringify([waiting, ended])
  assert.ok(!feedback.includes(privateUid) && !feedback.includes(next.id))
  assert.equal(g.run?.phase, 'movement')
  assert.equal(g.run?.position, 2)
  assert.deepEqual(g.servers.find((s) => s.id === 'rd')!.ice, [next])
  step(g, 'continue')
  assert.equal(g.run?.ice, next)
  assert.equal(g.run?.position, 1)
})

test('Even a single required sacrifice stays visible unless the install already names that ice', () => {
  for (const planned of [false, true]) {
    const g = fixture()
    const old = install(g, 'palisade', 'rd')
    const incoming = add(g, 'ping')
    g.corp.credits = 0
    start(g)
    const installHere = destination(g, incoming)
    assert.equal(installHere.serverInstall?.minimum, 1)
    g.apply('corp', installHere.key, planned ? { trashInstalled: [old.uid] } : {})
    if (!planned) {
      assert.equal(old.zone, 'installed')
      const [sacrifice] = g.project('corp').actions
      assert.equal(sacrifice.pickPurpose, 'replace')
      assert.equal(sacrifice.card, old.uid)
      assert.deepEqual(g.project('runner').actions, [])
      g.apply('corp', sacrifice.key)
    }
    assert.equal(old.zone, 'discard')
    assert.equal(incoming.zone, 'installed')
    assert.equal(g.corp.credits, 0)
  }
})
