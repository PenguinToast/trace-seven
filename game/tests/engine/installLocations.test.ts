import assert from 'node:assert/strict'
import test from 'node:test'
import { installHostUid } from '../../engine/installLocation.ts'
import { add, fixture, live, start, step } from '../rulings/corpRulingsHelpers.ts'
import { board, exercise, pick, scored, use } from '../rulings/legacyBoardHelpers.ts'
import { play, put, run } from '../rulings/rigCases.ts'
import { reopen } from './restore.ts'

test('a hosted install from Archives keeps its optional reveal after a restart', () => {
  const g = fixture(true)
  const host = live(g, 'full_immersion_recstudio')
  const agenda = add(g, 'stoke_the_embers', 'discard')
  const friends = add(g, 'friends_in_high_places')
  start(g)
  step(g, 'play', friends)
  step(g, 'select', agenda)
  const credits = g.corp.credits
  const destination = g.project('corp').actions.find(a => installHostUid(a.server) === host.uid)
  assert.ok(destination)
  g.apply('corp', destination.key)
  assert.equal(agenda.host, host)
  assert.ok(!JSON.stringify(g.project('runner')).includes(agenda.id))

  for (const reveal of [false, true]) {
    const restored = reopen(g)
    const choice = restored.project('corp').actions.find(a => a.answer === reveal)
    assert.ok(choice)
    restored.apply('corp', choice.key)
    const installed = restored.installed('corp').find(t => t.uid === agenda.uid)!
    if (reveal) step(restored, 'select', installed)
    assert.equal(installed.counters.advancement ?? 0, reveal ? 1 : 0)
    assert.equal(restored.corp.credits, credits + (reveal ? 2 : 0))
    assert.equal(restored.project('runner').log.some(line => line.includes(agenda.card.title)), reveal)
  }
})

test('Bloom excludes a host even when the ice could ordinarily install on it', () => {
  const g = fixture()
  const host = live(g, 'awakening_center', 'rd')
  live(g, 'bloom', 'hq')
  start(g)
  const card = add(g, 'viktor_1_0')
  assert.ok(g.destinations(card).some(s => 'hostUid' in s && s.hostUid === host.uid))
  for (let i = 0; i < 20; i++) {
    const v = g.project(g.actingSeat)
    const offer = v.actions.find(a => v.run && a.card === card.uid)
    if (offer) {
      g.apply(v.side, offer.key)
      const copy = reopen(g)
      const options = copy.project('corp').actions
      assert.deepEqual(options, g.project('corp').actions)
      assert.deepEqual(options.map(a => a.label), ['R&D', 'Archives', 'New remote'])
      copy.apply('corp', options[0].key)
      assert.equal(copy.servers.find(s => s.id === 'rd')!.ice[0].id, card.id)
      return
    }
    const choice = v.actions.find(a => a.kind === 'run' && a.server === 'hq') ??
      v.actions.find(a => ['credit', 'continue', 'end-turn'].includes(a.kind)) ??
      v.actions.find(a => a.card !== card.uid)!
    g.apply(v.side, choice.key)
  }
  assert.fail('Bloom did not offer the install')
})

test('an install protecting another server cannot go on a host at either server', () => {
  for (const id of ['tributary', 'ablative_barrier']) {
    const g = fixture()
    g.corp.credits = 20
    live(g, 'awakening_center', 'hq')
    live(g, 'awakening_center', 'rd')
    const ice = id === 'tributary' ? live(g, id, 'hq') : put(g, id, 'hq')
    const target = add(g, 'viktor_1_0')
    g.runner.points = 3
    const r = run(g, ice)
    if (id === 'tributary') r.phase = 'encounter-ice'
    play(id === 'tributary' ? g.fireSub(ice, r.subs[0]) : g.rez(ice), d => {
      if (d.options.some(a => a.server === 'rd'))
        assert.deepEqual(d.options.map(a => a.server), ['rd', 'archives', 'new'])
      return pick(d, target, /^R&D/, 'No')
    })
    assert.ok(g.servers.find(s => s.id === 'rd')!.ice.includes(target))
  }
})

test('each ice position is offered once even when the server can host that ice', () => {
  const g = board()
  live(g, 'awakening_center', 'rd')
  const card = add(g, 'viktor_1_0')
  use(g, scored(g, 'timely_public_release', 1), d => {
    const positions = d.options.filter(a => a.label.startsWith('R&D'))
    if (positions.length) assert.equal(positions.length, 1)
    return pick(d, card, /^R&D/, 'Decline')
  })
  assert.ok(g.servers.find(s => s.id === 'rd')!.ice.includes(card))
})

test('installing in a remote root excludes hosts but retains new remotes', () => {
  for (const id of ['peer_review', 'kakurenbo', 'digital_rights_management']) {
    const g = board()
    live(g, 'full_immersion_recstudio', 'new')
    const card = add(g, 'hostile_takeover', id === 'kakurenbo' ? 'discard' : 'hand')
    g.corp.clicks = 5
    exercise(g.operation(add(g, id), 0), d => {
      if (d.options.some(a => a.server === 'new'))
        assert.ok(d.options.every(a => a.server === 'new' || a.server?.startsWith('remote')))
      return Math.max(0, d.options.findIndex(a => a.card === card.uid || a.server === 'new' || a.label === 'Done'))
    })
    assert.ok(g.servers.some(s => s.root.includes(card)))
  }
})
