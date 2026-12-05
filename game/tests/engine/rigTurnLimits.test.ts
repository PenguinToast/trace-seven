import assert from 'node:assert/strict'
import test from 'node:test'
import { basics } from '../../engine/actions.ts'
import { add, fixture, next, options, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { fixture as table, pick } from '../rulings/corpRulingsHelpers.ts'

test('Makler spends only the breaking copy’s refund, and can still break the next barrier', () => {
  const g = fixture(), first = put(g, 'makler'), second = put(g, 'makler')
  const ice = rez(g, 'palisade', 'new')
  const spent = () => g.project('corp').rig.map(f => f.turnLimits?.[0].used)
  function breakWith(uid: string) {
    const before = g.runner.credits
    play(g.makeRun(ice.server!), d => {
      const i = d.options.findIndex(o => o.kind === 'dynamic-ability' && o.card === uid)
      return i >= 0 ? i : next(d)
    })
    return before - g.runner.credits
  }
  assert.deepEqual(spent(), [false, false])
  assert.equal(breakWith(second.uid), 3)
  assert.deepEqual(spent(), [false, true])
  assert.equal(breakWith(second.uid), 4)
  assert.deepEqual(spent(), [false, true])
  assert.equal(breakWith(first.uid), 3)
  assert.deepEqual(spent(), [true, true])
  g.serial++
  assert.deepEqual(spent(), [false, false])
})

test('Declining Q-Loop closes the preview. Reinstalling restores only its paid ability', () => {
  const g = fixture(), loop = put(g, 'prognostic_q_loop')
  const spent = () => g.project('runner').rig[0].turnLimits?.map(limit => limit.used)
  const top = g.runner.deck[0]
  play(g.makeRun('hq'), d => d.focus === loop ? d.options.findIndex(o => o.answer === false) : next(d))
  assert.deepEqual(spent(), [true, false])
  assert.ok(!g.project('runner').events?.some(event => event.kind === 'reveal'))
  use(g, loop)
  assert.deepEqual(spent(), [true, true])
  assert.equal(g.runner.deck[0], top)
  play(g.trash(loop))
  assert.equal(g.project('runner').runner.discard[0].turnLimits, undefined)
  play(g.install(loop))
  assert.deepEqual(spent(), [true, false])
  assert.equal(options(g, loop).length, 1)
})

test('The Artist distinguishes an unavailable install from each of its two spent actions', () => {
  const g = fixture(), artist = put(g, 'the_artist')
  const spent = () => g.project('runner').rig[0].turnLimits?.map(limit => limit.used)
  assert.equal(options(g, artist).length, 1)
  assert.deepEqual(spent(), [false, false])
  add(g, 'cleaver')
  use(g, artist, 'action', next, 1)
  assert.deepEqual(spent(), [false, true])
  use(g, artist)
  assert.deepEqual(spent(), [true, true])
})

test('A late copy of The Back cannot disclose a private Q-Loop peek to the Corp or spectators', () => {
  for (const peek of [true, false]) {
    const g = table(true)
    g.active = 'runner'
    g.serial = 2
    g.corp.hand = []
    const loop = put(g, 'prognostic_q_loop')
    play(g.makeRun('hq'), d => d.focus === loop ? d.options.findIndex(o => o.answer === peek) : next(d))
    const back = put(g, 'the_back')
    for (const viewer of ['runner', 'omni', 'corp', 'spectator'] as const) {
      const card = g.project(viewer).rig.find(f => f.uid === back.uid)!
      if (viewer === 'runner' || viewer === 'omni') assert.equal(card.turnLimits?.[0].used, peek)
      else assert.equal(card.turnLimits, undefined)
    }
  }
})

test('Verbal Plasticity only tracks basic draws on the Runner’s turn', () => {
  for (const side of ['corp', 'runner'] as const) {
    const g = fixture()
    put(g, 'verbal_plasticity')
    g.active = side
    play(basics(g, side, []).find(o => o.kind === 'draw')!.exec!())
    assert.equal(g[side].hand.length, side === 'runner' ? 2 : 1)
    assert.equal(g.project('runner').rig[0].turnLimits?.[0].used, side === 'runner' ? true : undefined)
  }
})

test('An installed connection on Hackerspace loses its limit while blanked by Klevetnik', () => {
  const g = fixture(), host = put(g, 'hackerspace')
  const connection = put(g, 'avgustina_ivanovskaya', undefined, d => pick(d, host))
  const hosted = () => g.project('corp').rig[0].hosted![0]
  assert.equal(hosted().turnLimits?.[0].used, false)
  const ice = put(g, 'klevetnik', 'hq')
  run(g, ice)
  play(g.rez(ice), d => pick(d, connection))
  assert.equal(hosted().suppressed?.source, ice.id)
  assert.equal(hosted().turnLimits, undefined)
})

test('Bankhar keeps the chosen server active through the last subroutine of its first encounter', () => {
  const g = fixture(), bankhar = put(g, 'tsakhia_bankhar_gantulga'), ice = rez(g, 'palisade')
  const spent = () => g.project('runner').rig.find(f => f.uid === bankhar.uid)?.turnLimits?.[0].used
  assert.equal(spent(), undefined)
  play(g.emit('turnStart'), d => pick(d, 'HQ'))
  assert.equal(spent(), false)
  add(g, 'sure_gamble')
  run(g, ice)
  play(g.encounterIce(ice), d => {
    if (d.phase === 'encounter-ice') assert.equal(spent(), false)
    return next(d)
  })
  assert.equal(g.runner.hand.length, 0)
  assert.equal(spent(), true)
  assert.equal(g.project('runner').choices, undefined)
})
