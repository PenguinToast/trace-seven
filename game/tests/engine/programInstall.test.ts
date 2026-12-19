import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidInstall, type Match } from '../../engine.ts'
import { hostMoves } from '../../logEvents.ts'
import { packBoard } from '../../engine/playback.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { programInstallTotals } from '../../programInstall.ts'
import { add, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function choice(g: Match, uid?: string) {
  const view = g.project('runner')
  const a = view.actions.find(a => uid ? a.card === uid : a.mode === 'decline')
  assert(a)
  return a
}

test('A Runner can review one affordable install, trash multiple programs together, or keep everything', () => {
  const g = fixture(true)
  g.active = 'runner'
  const first = install(g, 'cleaver'), second = install(g, 'rezeki')
  const incoming = add(g, 'unity')
  start(g)
  const plain = reopen(g)
  const play = choice(g, incoming.uid)
  assert.equal(play.programInstall, 'optional')
  plain.apply('runner', play.key)
  assert.equal(plain.memory(), 3)
  g.apply('runner', play.key, { reviewPrograms: true })
  assert.equal(incoming.zone, 'installing')
  const v = g.project('runner')
  assert(v.programInstall)
  assert(!g.project('corp').programInstall && !g.project('spectator').programInstall)
  assert(!('programInstall' in packBoard(v)))
  const keep = reopen(g)
  keep.apply('runner', choice(keep).key, { trashInstalled: [] })
  assert.equal(keep.memory(), 3)
  assert.equal(keep.runner.credits, plain.runner.credits)
  const plan = { trashInstalled: [first.uid, second.uid] }
  const key = choice(g, first.uid).key
  const recorded = playedMove(v, key, plan)
  assert(recorded.kind === 'select')
  assert.deepEqual(recorded.targets.map(t => 'id' in t && t.id), ['cleaver', 'rezeki'])
  const restored = reopen(g)
  for (const game of [restored, g]) game.apply('runner', key, plan)
  assert.deepEqual(g.frame(), restored.frame())
  assert.equal(g.memory(), 1)
  assert.equal(incoming.zone, 'installed')
  assert.deepEqual([first.zone, second.zone], ['discard', 'discard'])
  assert(!g.project('runner').reviewPrograms)
})

test('A mandatory memory decision allows extra trashes but rejects an insufficient or unaffordable set atomically', () => {
  const g = fixture()
  g.active = 'runner'
  const first = install(g, 'cleaver'), second = install(g, 'unity')
  const third = install(g, 'leech')
  install(g, 'leech')
  const incoming = add(g, 'principia')
  g.runner.credits = 3
  start(g)
  const play = choice(g, incoming.uid)
  assert.equal(play.programInstall, 'required')
  g.apply('runner', play.key)
  const before = g.project('runner')
  assert(before.programInstall)
  assert(!before.actions.some(a => a.mode === 'decline'))
  assert(!programInstallTotals(before.programInstall, []).valid)
  assert(!programInstallTotals(before.programInstall, [first.uid, second.uid]).valid)
  const key = choice(g, first.uid).key
  for (const ids of [[], [first.uid, first.uid], [first.uid, incoming.uid], [second.uid], [first.uid, second.uid]]) {
    assert.throws(() => g.apply('runner', key, { trashInstalled: ids }), InvalidInstall)
    assert.deepEqual(g.project('runner'), before)
  }
  g.apply('runner', key, { trashInstalled: [first.uid, third.uid] })
  assert.equal(g.memory(), 3)
  assert.equal(g.runner.credits, 0)
  assert.equal(second.zone, 'installed')
  assert.equal(incoming.zone, 'installed')
})

test('A private next-install stop survives non-program actions and a reload, including a sole automatic Madani install', () => {
  let g = fixture(true)
  g.active = 'runner'
  const first = install(g, 'cleaver'), host = install(g, 'madani'), incoming = add(g, 'unity')
  g.host(host, incoming)
  const hardware = add(g, 'docklands_pass')
  start(g)
  g.apply('runner', 'review-programs')
  assert(g.project('runner').reviewPrograms)
  assert(!g.project('corp').reviewPrograms && !g.project('spectator').reviewPrograms)
  assert(!('reviewPrograms' in packBoard(g.project('runner'))))
  g.apply('runner', choice(g, hardware.uid).key)
  g = reopen(g)
  assert(g.project('runner').reviewPrograms)
  const fromHost = g.project('runner').actions.find(a => a.card === host.uid && a.abilityMode === 'install')!
  g.apply('runner', fromHost.key)
  assert(g.project('runner').programInstall)
  assert(!g.project('runner').reviewPrograms)
  g.apply('runner', choice(g, first.uid).key, { trashInstalled: [first.uid] })
  assert(g.rig.some(q => q.uid === incoming.uid))
  assert(g.runner.discard.some(q => q.uid === first.uid))
})

test('Arissana shows even one free program before committing to its run-end trash', () => {
  for (const id of ['marjanah', 'leech']) {
    const g = fixture()
    g.active = 'runner'
    const ari = identity(g, 'arissana_rocha_nahu_street_artist')
    const old = install(g, 'cleaver')
    if (id === 'leech') install(g, 'dzmz_optimizer')
    start(g)
    for (const p of g.runner.hand.slice()) g.move(p, 'deck')
    const incoming = add(g, id)
    step(g, 'credit')
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    step(g, 'ability', ari)
    const pick = choice(g, incoming.uid)
    assert.equal(pick.installCost, 0)
    assert.equal(pick.programInstall, 'optional')
    assert.equal(incoming.zone, 'hand')

    const direct = reopen(g)
    direct.apply('runner', pick.key)
    assert(!direct.project('runner').programInstall)
    assert(direct.rig.some(q => q.uid === incoming.uid))
    assert(direct.rig.some(q => q.uid === old.uid))

    g.apply('runner', pick.key, { reviewPrograms: true })
    assert.equal(old.zone, 'installed')
    g.apply('runner', choice(g, old.uid).key, { trashInstalled: [old.uid] })
    assert.equal(old.zone, 'discard')
    assert.equal(incoming.zone, 'installed')
    step(g, 'jack-out')
    assert.equal(incoming.zone, 'discard')
  }
})

test('Always privately reviews successive eligible installs, including automatic installs, until the Runner switches back to Smart', () => {
  let g = fixture(true)
  g.active = 'runner'
  const host = install(g, 'madani'), automatic = add(g, 'unity')
  g.host(host, automatic)
  const first = add(g, 'cleaver'), next = add(g, 'leech'), last = add(g, 'rezeki')
  g.runner.credits = 20
  start(g)
  assert.throws(() => g.apply('corp', 'stop/program-install/always'))
  assert.throws(() => g.apply('runner', 'stop/program-install/pass'))
  g.apply('runner', 'stop/program-install/always')
  assert(!g.project('corp').stops?.['program-install'] && !g.project('spectator').stops)
  assert(!('stops' in packBoard(g.project('runner'))))
  // There are no installed programs yet. Madani's hosted card is uninstalled.
  g.apply('runner', choice(g, first.uid).key)
  assert.equal(first.zone, 'installed')
  assert(!g.project('runner').programInstall)
  g = reopen(g)
  const fromHost = g.project('runner').actions.find(a => a.card === host.uid && a.abilityMode === 'install')!
  g.apply('runner', fromHost.key)
  assert(g.project('runner').programInstall)
  g.apply('runner', choice(g).key, { trashInstalled: [] })
  g.apply('runner', choice(g, next.uid).key)
  assert(g.project('runner').programInstall)
  // Changing settings cannot silently answer an outstanding review.
  g.apply('runner', 'stop/program-install/smart')
  g.apply('runner', choice(g, first.uid).key, { trashInstalled: [first.uid] })
  g.apply('runner', choice(g, last.uid).key)
  assert(g.rig.some(q => q.uid === last.uid))
})

test('Neither Always nor Stop at all windows offers a review if the only installed program is the incoming card’s host', () => {
  for (const setting of ['stop/program-install/always', 'windows']) {
    const g = fixture()
    g.active = 'runner'
    const muse = add(g, 'muse'), unity = add(g, 'unity', 'discard')
    g.runner.credits = 10
    start(g)
    g.apply('runner', choice(g, muse.uid).key)
    g.apply('runner', setting)
    g.apply('runner', g.project('runner').actions.find(a => a.label === 'Heap')!.key)
    g.apply('runner', choice(g, unity.uid).key)
    assert(!g.project('runner').programInstall)
    assert.equal(unity.zone, 'installed')
    assert.equal(unity.host, muse)
    const v = g.project('runner')
    const event = v.events!.findLast(e => e.kind === 'install')!
    assert.equal(event.kind, 'install')
    assert.equal(event.host, muse.uid)
    assert.equal(event.uid, unity.uid)
    assert.deepEqual(v.logMessages!.at(event.at - v.logCount! - 1)!.cause,
      { kind: 'card', id: muse.id, uid: muse.uid })
    assert.equal(event.action?.uid, muse.uid)
  }
})

test('An effect picker protects the incoming host and a later install accounts for its hosted program', () => {
  const g = fixture()
  g.active = 'runner'
  const first = install(g, 'cleaver')
  const muse = add(g, 'muse'), unity = add(g, 'unity', 'discard')
  const mayfly = add(g, 'mayfly')
  g.runner.credits = 10
  start(g)
  g.apply('runner', choice(g, muse.uid).key)
  g.apply('runner', g.project('runner').actions.find(a => a.label === 'Heap')!.key)
  const target = choice(g, unity.uid)
  assert.equal(target.programInstall, 'optional')
  g.apply('runner', target.key, { reviewPrograms: true })
  assert(!g.project('runner').actions.some(a => a.card === muse.uid))
  g.apply('runner', choice(g).key, { trashInstalled: [] })
  assert.equal(unity.host, muse)
  g.apply('runner', choice(g, mayfly.uid).key)
  const review = g.project('runner').programInstall!
  const total = programInstallTotals(review, [muse.uid])
  assert(total.removed.has(unity.uid))
  assert.equal(total.memory, programInstallTotals(review, [muse.uid, unity.uid]).memory)
  g.apply('runner', choice(g, muse.uid).key, { trashInstalled: [muse.uid] })
  assert.equal(g.memory(), total.memory)
  assert.deepEqual([muse.zone, unity.zone, first.zone], ['discard', 'discard', 'installed'])
})

test('Dropping on an installed program preselects the exact copy and lets the Runner change their mind', () => {
  const g = fixture()
  g.active = 'runner'
  const first = install(g, 'unity'), second = install(g, 'unity')
  const host = install(g, 'madani'), uninstalled = add(g, 'rezeki')
  g.host(host, uninstalled)
  const incoming = add(g, 'cleaver')
  start(g)
  const play = choice(g, incoming.uid)
  assert.deepEqual(play.programTargets, [first.uid, second.uid])
  for (const reviewPrograms of [incoming.uid, host.uid, uninstalled.uid])
    assert.throws(() => g.apply('runner', play.key, { reviewPrograms }), InvalidInstall)
  g.apply('runner', play.key, { reviewPrograms: second.uid })
  assert.equal(g.project('runner').programInstall?.target, second.uid)
  assert.equal(second.zone, 'installed')
  assert.equal(incoming.zone, 'installing')
  assert.equal(reopen(g).project('runner').programInstall?.target, second.uid)
  g.apply('runner', choice(g, first.uid).key, { trashInstalled: [first.uid] })
  assert.deepEqual([first.zone, second.zone, incoming.zone], ['discard', 'installed', 'installed'])
  assert(!g.installs.programTarget)
})

test('Choosing an ice host before installation preserves the drop target through recovery', () => {
  let g = fixture()
  g.active = 'runner'
  install(g, 'palisade', 'rd')
  const ice = install(g, 'palisade', 'hq')
  const target = install(g, 'cleaver')
  const incoming = add(g, 'botulus')
  start(g)
  g.apply('runner', choice(g, incoming.uid).key, { reviewPrograms: target.uid })
  g = reopen(g)
  g.apply('runner', choice(g, ice.uid).key)
  assert.equal(g.project('runner').programInstall?.target, target.uid)
  g.apply('runner', choice(g).key, { trashInstalled: [] })
  assert(g.rig.some(q => q.uid === incoming.uid && q.host?.uid === ice.uid))
  assert(g.rig.some(q => q.uid === target.uid))
  assert(!g.installs.programTarget)
})

test('Moving an installed trojan retains its installation, destination and public cause without exposing the ice', () => {
  const g = fixture(true)
  g.active = 'runner'
  const first = live(g, 'palisade', 'hq'), second = install(g, 'vertigo', 'rd')
  const trojan = add(g, 'hush')
  start(g)
  const before = g.frame()
  step(g, 'play', trojan)
  step(g, 'select', first)
  const marks = trojan.marks
  step(g, 'ability', trojan)
  assert.equal(trojan.marks, marks)
  assert.equal(trojan.host, second)
  const restored = reopen(g)
  for (const seat of ['corp', 'runner', 'spectator'] as const) {
    const v = restored.project(seat)
    const arrival = hostMoves(before[seat]!, v).get(trojan.uid)!
    assert.equal(arrival.host, second.uid)
    const entry = v.logMessages!.at(arrival.at - v.logCount! - 1)!
    const click = v.boardReceipts!.find(r => r.kind === 'clicks')!
    assert.deepEqual(entry.cause, { kind: 'card', id: trojan.id, uid: trojan.uid })
    assert.equal(click.action?.uid, trojan.uid)
    assert.deepEqual(entry.action, click.action)
    assert.match(entry.raw, /hosts Hush/)
    assert.doesNotMatch(JSON.stringify(entry), /vertigo/i)
  }
})
