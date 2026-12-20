import assert from 'node:assert/strict'
import test from 'node:test'
import { advanceReason } from '../../engine/actions.ts'
import { choiceValue } from '../../engine/api.ts'
import { pricedChoice, wireTerms } from '../../engine/choices.ts'
import { InvalidPick } from '../../engine/groupPick.ts'
import { installFee, waiveInstallCost } from '../../engine/installPlan.ts'
import { add, agenda, exercise, fixture, install, live, pass, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { save } from './restore.ts'

test('Gish Gallop can score from a hidden root at turn start without advancements', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_gish_gallop', 'new')
  assert.ok(!p.faceup && !g.canScore(p))
  exercise(g.emit('turnStart'), d => pick(d, 'No'))
  assert.equal(p.zone, 'installed')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.ok(g.corp.scored.includes(p))
})

test('Plausible Deniability protects repeated central accesses for just one turn, once per game', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'reboot_plausible_deniability', 'deck')
  run(g)
  const credits = g.corp.credits
  exercise(g.access(p), d => pick(d, 'Yes', /Pay 2/))
  exercise(g.access(p))
  assert.equal(g.corp.credits, credits - 2)
  assert.equal(p.zone, 'deck')
  delete g.flags['lockSteal:' + p.id]
  exercise(g.access(p))
  assert.ok(g.runner.scored.includes(p))
})

test('Declining Plausible Deniability lets the Runner steal without spending the once-per-game defense', () => {
  const g = fixture()
  start(g)
  const p = add(g, 'reboot_plausible_deniability', 'hand')
  run(g).server = 'hq'
  const credits = g.corp.credits
  exercise(g.access(p), pass)
  assert.ok(g.runner.scored.includes(p))
  assert.equal(g.corp.credits, credits)
  assert.ok(!g.corp.identity.marks.deniability)
})

test('Mindmap needs an actual grip card to pay its steal cost', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_mindmap_optimization', 'new')
  for (const t of [...g.runner.hand]) g.move(t, 'discard')
  g.runner.core = 1
  assert.equal(g.advancement(p), p.card.advancement! - 1)
  run(g)
  exercise(g.access(p))
  assert.equal(p.zone, 'installed')
  const card = add(g, 'sure_gamble')
  const muscle = live(g, 'ben_musashi', p.server)
  add(g, 'cleaver')
  exercise(g.access(p))
  assert.equal(p.zone, 'installed')
  g.move(muscle, 'discard')
  exercise(g.access(p), d => pick(d, /Steal/i, card))
  assert.ok(g.runner.scored.includes(p))
  assert.equal(card.zone, 'discard')
})

test('CAMB advances itself despite the basic advance restriction, then Netbranes can move one counter', () => {
  const g = fixture()
  start(g)
  const p = install(g, 'reboot_project_camb', 'new')
  const t = install(g, 'reboot_adaptive_netbranes', 'new')
  assert.ok(p.faceup && advanceReason(g, p))
  g.corp.badPub = 2
  for (let i = 0; i < 4; i++) exercise(g.emit('turnEnd'))
  assert.equal(p.counters.advancement, 4)
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.advancement(t), t.card.advancement! - 1)
  t.counters.advancement = g.advancement(t)
  exercise(g.score(t))
  const ice = install(g, 'ice_wall', 'rd')
  run(g)
  exercise(g.emit('runStart'), pass)
  assert.equal(p.counters.advancement, 4)
  exercise(g.emit('runStart'), d => pick(d, p, ice))
  assert.equal(p.counters.advancement, 3)
  assert.equal(ice.counters.advancement, 1)
})

test('Oskoreia retargets after a score and its toll counts as spending during a run', () => {
  const g = fixture()
  start(g)
  const p = agenda(g, 'reboot_project_oskoreia')
  exercise(g.score(p), d => d.options.findIndex(o => o.pickPurpose === 'targetServer' && o.mode === 'hq'))
  assert.equal(p.marks['server:hq'], 1)
  exercise(g.score(agenda(g, 'reboot_smear_campaign')), d =>
    d.options[0].pickPurpose === 'order' ? 0 :
      d.options.findIndex(o => o.pickPurpose === 'targetServer' && o.mode === 'rd'))
  assert.equal(g.corp.badPub, 1)
  assert.equal(p.marks['server:hq'], undefined)
  assert.equal(p.marks['server:rd'], 1)
  run(g)
  g.runner.clicks = 2
  exercise(g.emit('runStart'), d => pick(d, /click/i))
  assert.equal(g.runner.clicks, 1)
  assert.equal(g.flags.firstRunClickLost, 1)
})

test('Oskoreia cannot take more than the Runner has when they keep their last click', () => {
  const g = fixture()
  start(g)
  exercise(g.score(agenda(g, 'reboot_project_oskoreia')), d => pick(d, 'Archives'))
  g.runner.clicks = 1
  g.runner.credits = 2
  run(g).server = 'archives'
  exercise(g.emit('runStart'), d => pick(d, /Lose/))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.runner.clicks, 1)
  assert.ok(!g.flags.firstRunClickLost)
})

test('Horoscope names a design, opens the grip and adds an unavoidable cost to basic or discounted installs', () => {
  const g = fixture()
  start(g)
  const p = agenda(g, 'reboot_oddly_specific_horoscope')
  const target = add(g, 'cleaver')
  exercise(g.score(p), d => Math.max(0, d.options.findIndex(o => o.id === target.id)))
  assert.equal(g.mod('openGrip'), 1)
  assert.equal(installFee(g, target), target.card.cost! + 3)
  assert.equal(installFee(g, target, waiveInstallCost(g)), 3)
  assert.equal(installFee(g, target, Infinity), 0)
})

test('Uncanny Compulsion fixes the two outer cards after shuffling the others', () => {
  const g = fixture()
  start(g)
  const cards = ['hedge_fund', 'ice_wall', 'enigma', 'rototurret'].map(id => add(g, id, 'discard'))
  const left = add(g, 'ice_wall', 'discard')
  exercise(g.score(agenda(g, 'reboot_uncanny_compulsion')), d => pick(d, ...cards))
  assert.equal(left.zone, 'discard')
  assert.ok(cards.every(t => g.corp.deck.includes(t)))
  assert.equal(g.corp.deck[0], cards[2])
  assert.equal(g.corp.deck.at(-1), cards[3])
})

test('All seven original Pulse offers preserve either A/B assignment and resolve only the chosen group after restore', () => {
  const g = fixture()
  start(g)
  const program = install(g, 'cleaver')
  const p = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', p)
  const corp = g.project('corp'), restoreCorp = save(g)
  const effects = ['Trash 1 installed program', '1 core damage', '2 net damage', '−2[click] next turn']
  assert.deepEqual(corp.splitEffects?.map(m => m.key), effects)
  assert.equal(corp.splitGroupA, undefined)
  assert.deepEqual(corp.actions.map(a => a.splitMask), [1, 3, 5, 7, 9, 11, 13])
  // Both original menus signed a plain choice with the mask as its rule value.
  function legacyKey(game: typeof g, mask: number, key: string) {
    const old = { kind: 'choice' as const, [choiceValue]: String(mask), label: '', labelMessage: { key: '' } }
    const id = pricedChoice({ side: game.actingSeat, phase: 'choice', focus: p, options: [] }, old)
    const token = game.signChoice('offer', [id, wireTerms(old), undefined])
    return key.split('.')[0] + '.' + token
  }
  for (const offer of corp.actions) {
    const mask = offer.splitMask!
    const key = legacyKey(g, mask, offer.key)
    assert.equal(offer.key, key)
    for (const reverseGroups of [false, true]) {
      const split = restoreCorp()
      assert.deepEqual(split.project('corp').splitEffects, corp.splitEffects)
      split.apply('corp', key, reverseGroups ? { reverseGroups } : undefined)
      const groups = reverseGroups ? [mask ^ 15, mask] : [mask, mask ^ 15]
      const offers = split.project('runner').actions, restoreRunner = save(split)
      assert.deepEqual(offers.map(a => a.splitMask), groups)
      for (const [i, chosen] of groups.entries()) {
        const restored = restoreRunner()
        const runner = restored.project('runner')
        assert.deepEqual(runner.splitEffects, corp.splitEffects)
        assert.equal(runner.splitGroupA, groups[0])
        assert.deepEqual(runner.actions, offers)
        assert.equal(offers[i].key, legacyKey(restored, chosen, offers[i].key))
        const label = offers[i].label
        assert.ok(label.startsWith(i ? 'B' : 'A'))
        for (const [bit, effect] of effects.entries())
          assert.equal(label.includes(effect), !!(chosen & (1 << bit)))
        assert.throws(() => restored.apply('runner', offers[i].key, { reverseGroups: true }), InvalidPick)
        restored.apply('runner', offers[i].key)
        const core = chosen & 2 ? 1 : 0, net = chosen & 4 ? 2 : 0
        assert.equal(restored.runner.discard.some(t => t.uid === program.uid), !!(chosen & 1))
        assert.equal(restored.runner.core, core)
        assert.equal(restored.runner.hand.length, g.runner.hand.length - core - net)
        assert.equal(restored.flags.nextClicks ?? 0, chosen & 8 ? -2 : 0)
        assert.equal(restored.actingSeat, 'corp')
      }
    }
  }
})

test('A Pulse group with only program trash remains legal if the rig has no eligible program', () => {
  const g = fixture()
  start(g)
  const hidden = install(g, 'cleaver')
  hidden.faceup = false
  const p = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', p)
  const { actions: choices, splitEffects } = g.project('corp')
  assert.equal(choices.length, 7)
  assert.equal(splitEffects?.[0].key, 'Nothing to trash')
  g.apply('corp', choices[0].key)
  const grip = g.runner.hand.length
  g.apply('runner', g.project('runner').actions[0].key)
  assert.equal(hidden.zone, 'installed')
  assert.equal(g.runner.hand.length, grip)
  assert.equal(g.runner.core, 0)
  assert.equal(g.flags.nextClicks ?? 0, 0)
  assert.equal(g.actingSeat, 'corp')
})

test('Reboot score-area income, retrieval, hand-size and trash effects share the ordinary card zones', () => {
  const g = fixture()
  start(g)
  const a = scored(g, 'reboot_nostalgiologists', 2)
  const hedge = add(g, 'hedge_fund', 'discard')
  use(g, a)
  assert.equal(a.counters.agenda, 1)
  assert.equal(hedge.zone, 'hand')
  live(g, 'viktor_1_0', 'rd')
  let credits = g.corp.credits
  exercise(g.score(agenda(g, 'reboot_chronal_retrofitting')))
  assert.equal(g.corp.credits, credits + 1)
  g.move(a, 'discard')
  const hardware = install(g, 'dorm_computer')
  const virtual = install(g, 'cookbook'), other = install(g, 'daily_casts')
  const reroute = agenda(g, 'reboot_power_grid_reroute')
  exercise(g.score(reroute), d => pick(d, 'Virtual resources only'))
  assert.equal(virtual.zone, 'discard')
  assert.equal(other.zone, 'installed')
  assert.equal(hardware.zone, 'installed')
  g.move(reroute, 'discard')
  exercise(g.score(agenda(g, 'reboot_power_grid_reroute')), d => pick(d, 'Hardware'))
  assert.equal(hardware.zone, 'discard')
  for (const t of [...g.corp.scored]) g.move(t, 'discard')
  scored(g, 'reboot_communalink_rollout')
  assert.equal(g.handSize('runner'), 6)
  g.runner.tags = 1
  assert.equal(g.handSize('corp'), 8)
  scored(g, 'reboot_zero_waste_agrefineries')
  credits = g.corp.credits
  const hq = g.corp.hand.length, grip = g.runner.hand.length
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.corp.hand.length, hq)
  assert.equal(g.runner.hand.length, grip)
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(g.corp.hand.length, hq + 1)
  assert.equal(g.runner.hand.length, grip + 1)
  assert.equal(g.corp.credits, credits + 1)
  exercise(g.draw('runner', 2))
  assert.equal(g.corp.credits, credits + 1)
})
