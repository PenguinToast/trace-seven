import { labeled, msg } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { add, exercise, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { registry } from '../../registry.ts'
import { createRun } from '../../engine/state.ts'
import { responseKey } from '../../engine/priority.ts'
import { choiceValue } from '../../engine/api.ts'
import { runState, stateDigest } from '../../engine/legacy/recovery.ts'
import { restoreReaction } from '../../engine/reactions.ts'

test('schema 4 mulligans and automatic start windows still reach their original positions', () => {
  // Fixed deck lists and semantic inputs. If this breaks, check compatibility
  // with persisted steps before changing the digest format or this fixture.
  const g = new Match('schema-3-sample', {
    name: 'Pinned', side: 'corp', identity: 'haas_bioroid_precision_design',
    cards: { hedge_fund: 6, palisade: 6 }, format: 'open',
  }, {
    name: 'Pinned', side: 'runner', identity: 'barry_baz_wong_tri_maf_veteran',
    cards: { sure_gamble: 6, cleaver: 6 }, format: 'open',
  })
  assert.equal(g.recoveryDigest(), '2:c88f89ce0f319de5ef6cc01365fe75cdb4fc956058dec02f1d527c73d1d34dba')
  g.resume('corp', {
    choice: '["corp","mulligan",null,null,"mulligan",null,null,null,null,null,null]', route: [],
  })
  assert.equal(g.recoveryDigest(), '2:89c0d5148216780b5ae78e97b832ac73d43c95ff53ea427a13038d05184bdddf')
  g.resume('runner', {
    choice: '["runner","mulligan",null,null,"keep",null,null,null,null,null,null]',
    route: [['corp/start-window', false], ['runner/start-window', false], ['reset/corp', false], ['split/corp', false]],
  })
  assert.equal(g.recoveryDigest(), '2:955524f76d6316a71c74ade93c288662e46bf74981d9c03a85356514eae2a99f')
})

test('a pending Konjin bid retains its original v2 digest, including a bid of zero', () => {
  // Recorded from the v2 verifier before moving the bid to the contest.
  const expected = [
    '2:a798dd40cce4441313d0ff498aa7a5df072e385fd598453f13c7ad487a4a81cf',
    '2:bd39efce620c69d34d7d66bc95d05232cef74b2c8ec20bc7065cc07e2e8f84f9',
  ]
  for (const [bid, digest] of expected.entries()) {
    const game = new Match('interaction', {
      name: 'Pinned', side: 'corp', identity: 'the_syndicate_profit_over_principle', cards: { konjin: 20 }, format: 'starter',
    }, {
      name: 'Pinned', side: 'runner', identity: 'the_catalyst_convention_breaker', cards: { cleaver: 20 }, format: 'starter',
    })
    for (const kind of ['keep', 'keep', 'play', 'credit', 'credit', 'end-turn', 'run', 'rez', 'choice']) {
      const side = game.actingSeat
      const move = game.project(side).actions.find(a => a.kind === kind && (!a.server || a.server === 'hq') &&
        (kind !== 'choice' || a.mode === bid))
      assert.ok(move)
      game.apply(side, move.key)
    }
    assert.equal(game.recoveryDigest(), digest)
  }
})

test('fresh rule state participates by default, even under names used for display in a seat view', () => {
  const g = fixture()
  const initial = g.recoveryDigest()
  const next = Object.assign(g, { extraWindow: { flags: { label: 1 } } })
  assert.notEqual(next.recoveryDigest(), initial)
  const pending = next.recoveryDigest()
  next.extraWindow.flags.label++
  assert.notEqual(next.recoveryDigest(), pending)
  const changed = g.recoveryDigest()
  g.uid()
  assert.notEqual(g.recoveryDigest(), changed)
})

test('recovery distinguishes a reinstalled card from the last ice encountered and respects hidden deck order', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'hq')
  g.run = createRun('hq', { lastEncountered: ice.marks })
  const encountered = g.recoveryDigest()
  ice.marks = { ...ice.marks }
  assert.notEqual(g.recoveryDigest(), encountered)
  const reinstalled = g.recoveryDigest()
  g.corp.deck.reverse()
  assert.notEqual(g.recoveryDigest(), reinstalled)
})

test('declared Runner types retain the v2 recovery digest independently of the live menu order', () => {
  const legacyTypes = ['event', 'program', 'hardware', 'resource']
  for (const id of ['engram_flush', 'saisentan']) {
    const g = fixture()
    const ice = install(g, id, 'hq')
    for (const [index, type] of legacyTypes.entries()) {
      g.run = createRun('hq', { ice, phase: 'encounter-ice' })
      exercise(registry[id].encounter!(g, ice), d => d.options.findIndex(o => o[choiceValue] === type))
      const digest = g.recoveryDigest()
      assert.deepEqual(Object.keys(g.run.boosts), ['cardType:' + ice.uid + ':' + type])
      g.run.boosts = { ['choice:' + ice.uid]: index }
      assert.equal(g.recoveryDigest(), digest)
    }
  }
})

test('v2 recovery recognizes a printed reaction, its source and an outstanding play-cost occurrence', () => {
  const g = fixture()
  const card = install(g, 'palisade', 'hq')
  const pending = { card, target: card, requiresActive: true, marks: card.marks }
  const event = { event: 'trash', target: card }
  const effect = () => {}
  for (const intrinsic of [true, undefined]) {
    const digest = stateDigest({
      resolving: { pending: [{ ...pending, trigger: 'trash', intrinsic }] },
      payments: { playCost: [{ ...event, intrinsic }] },
    }, '')
    assert.equal(digest, stateDigest({
      resolving: { pending: [{ ...pending, rule: intrinsic ? 'trash' : 'on/trash', effect }] },
      payments: { playCost: [{ ...event, extra: intrinsic && effect }] },
    }, ''))
  }
})

test('a restored Saisentan bonus cannot trigger itself or suppress a different copy', () => {
  const g = fixture()
  const first = live(g, 'saisentan', 'hq')
  const second = live(g, 'saisentan', 'rd')
  g.runner.hand = []
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  const run = g.run = createRun('hq', { ice: first, phase: 'encounter-ice', boosts: { addedSub: 1 } })
  exercise(registry.saisentan.encounter!(g, first))
  restoreReaction({
    owner: { mechanic: 'trigger' }, state: { g, event: 'trash', owner: 'corp', ordered: false },
    control: { g, side: 'corp', source: { card: first } },
  })
  const { activeCard, ...legacy } = g.resolving!
  assert.equal(activeCard, first)
  assert.equal(
    stateDigest({ run: runState(run, g.resolving), resolving: g.resolving }, ''),
    stateDigest({ run: runState({ ...run, boosts: { ...run.boosts, addedSub: 0 } }), resolving: legacy }, ''),
  )
  exercise(registry.saisentan.on!.trash(g, first))
  assert.equal(g.runner.hand.length, 5)
  run.ice = second
  exercise(registry.saisentan.encounter!(g, second))
  exercise(g.damage(1, 'net', second))
  assert.equal(g.runner.hand.length, 3)
})

test('a remembered priority pass follows ability targets and ignores rewording and menu order', () => {
  const g = fixture()
  const pass = (label: string, target: string, reverse = false) => {
    const options = [
      { kind: 'ability', card: 'ability-source', target, ...labeled(msg(label)) },
      { kind: 'ability', card: 'other-source', ...labeled(msg('Charge')) },
    ]
    return responseKey(g, 'runner', reverse ? options.reverse() : options)
  }
  assert.equal(pass('Break', 'ice1'), pass('Break this subroutine', 'ice1', true))
  assert.notEqual(pass('Break', 'ice1'), pass('Break', 'ice2'))
})
