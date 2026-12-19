import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { registry } from '../../registry.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d)

test('Logos recovers any stack card on score. Iain draws income only while behind. Window draws the bottom card', () => {
  const g = runner()
  install(g, 'logos')
  const window = install(g, 'window')
  const desired = add(g, 'legwork', 'deck')
  assert.equal(g.handSize('runner'), 6)
  assert.equal(g.maxMemory(), 5)
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.credits, 30)
  const agenda = install(g, 'hostile_takeover', 'new')
  agenda.counters.advancement = g.advancement(agenda)
  exercise(g.score(agenda), d => d.options.some(o => o.card === desired.uid) ? pick(d, desired) : yes(d))
  assert.equal(desired.zone, 'hand')
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.credits, 32)
  const bottom = g.runner.deck.at(-1)!
  use(g, window)
  assert.equal(bottom.zone, 'hand')
  const fourth = g.runner.deck[3]
  exercise(g.play(add(g, 'express_delivery')), d => pick(d, fourth))
  assert.equal(fourth.zone, 'hand')
})

test('Planned Assault ignores the extra click of a Double. Ken and Public Terminal discount only run events', () => {
  const g = runner()
  identity(g, 'ken_express_tenma_disappeared_clone')
  install(g, 'public_terminal')
  const run = add(g, 'running_interference', 'deck')
  const plan = add(g, 'planned_assault')
  g.runner.clicks = 1
  exercise(g.play(plan), d => d.options.some(o => o.card === run.uid) ? pick(d, run) : pass(d))
  assert.equal(g.runner.clicks, 0)
  assert.equal(run.zone, 'discard')
  assert.equal(g.runner.credits, 32 - plan.card.cost! - run.card.cost!)
  assert.equal(g.flags.playedRunEvent, 1)
  for (let i = 0; i < 3; i++) add(g, 'hedge_fund')
  let accessed = 0
  exercise(g.play(add(g, 'legwork')), d => { accessed = Math.max(accessed, g.run?.accessed || 0); return pass(d) })
  assert.equal(accessed, 3)
})

test('Feint bypasses two walls and earns the Silhouette trigger but cannot breach. HQ success enables Bug and S&W', () => {
  const g = runner()
  identity(g, 'silhouette_stealth_operative')
  const bug = add(g, 'bug')
  assert.equal(g.canInstall(bug), false)
  const pistol = install(g, 'unregistered_s_w_35')
  activate(g, install(g, 'ice_wall', 'hq'))
  activate(g, install(g, 'ice_wall', 'hq'))
  const ash = install(g, 'ash_2x3zb9cy', 'new')
  exercise(g.play(add(g, 'feint')), d => d.focus === g.runner.identity ? pick(d, ash) : pass(d))
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(g.flags['breach:hq'], undefined)
  exercise(g.install(bug))
  activate(g, ash)
  use(g, pistol, d => pick(d, ash))
  assert.equal(ash.zone, 'discard')
  assert.equal(g.runner.clicks, 2)
  const before = g.runner.credits
  exercise(g.draw('corp', 2), yes)
  assert.equal(g.runner.credits, before - 4)
})

test('Security Testing replaces the first success on a chosen server. Early Bird returns a click', () => {
  const g = runner()
  install(g, 'security_testing')
  exercise(g.emit('turnStart'), d => pick(d, 'HQ'))
  const bird = add(g, 'early_bird')
  exercise(g.play(bird), d => pick(d, 'HQ'))
  assert.equal(g.runner.clicks, 5)
  assert.equal(g.runner.credits, 32 - bird.card.cost!)
  assert.equal(g.flags['breach:hq'], undefined)
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.flags['breach:hq'], 1)
  g.flags.acted = 1
  assert.equal(g.canPlay(add(g, 'early_bird')), false)
})

test('Push Your Luck conceals the amount until the Corp guesses, pays either way and doubles a winning stake', () => {
  for (const correct of [false, true]) {
    const g = runner(), event = add(g, 'push_your_luck')
    exercise(g.play(event), d => {
      if (d.side === 'runner') return 7
      assert.equal(g.runner.credits, 30 - event.card.cost!)
      assert.ok(!d.prompt?.includes('7'))
      return +correct
    })
    assert.equal(g.runner.credits, 30 - event.card.cost! + (correct ? -7 : 7))
  }
})

test('Grappling Hook breaks only one of two subs and trashes Q-Coherence Chip when used', () => {
  const g = runner()
  activate(g, install(g, 'rototurret', 'hq'))
  const chip = install(g, 'q_coherence_chip')
  const hook = add(g, 'grappling_hook'), virus = add(g, 'medium')
  exercise(g.play(add(g, 'mass_install')), d => pick(d, hook, virus))
  assert.equal(hook.zone, 'installed')
  let rows: NonNullable<typeof g.run>['subs'] = []
  exercise(g.makeRun('hq'), d => {
    if (!rows.length && d.phase === 'encounter-ice' && d.options.some(o => o.card === hook.uid)) {
      rows = [...g.run!.subs]
      return g.cardPoolVersion < 6 ? pick(d, hook) : d.options.findIndex(o => o.card === hook.uid && o.label.includes('#2'))
    }
    return pass(d)
  })
  assert.equal(rows.filter(row => row.broken).length, 1)
  assert.equal(hook.zone, 'discard')
  assert.equal(chip.zone, 'discard')
  assert.equal(virus.zone, 'installed')
  assert.equal(g.flags.success, undefined)
})

test('Connection payments, Donut surcharge and Bagbiter hand limit. Tri-maf damages only on installed trash', () => {
  const g = runner()
  const oracle = install(g, 'oracle_may')
  const contact = install(g, 'tri_maf_contact')
  const predicted = add(g, 'legwork', 'deck')
  use(g, oracle, d => pick(d, 'Event'))
  assert.equal(predicted.zone, 'hand')
  assert.equal(g.runner.credits, 32)
  install(g, 'theophilius_bagbiter')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.handSize('runner'), 0)
  use(g, contact)
  assert.equal(g.handSize('runner'), 2)
  assert.equal(registry[contact.id].abilities!(g, contact, 'runner', 'action').length, 0)
  install(g, 'donut_taganes')
  const event = add(g, 'calling_in_favors')
  assert.equal(g.playCost(event), event.card.cost! + 1)
  assert.equal(g.playCost(add(g, 'hedge_fund')), 6)
  const n = g.rig.filter(p => g.subtype(p, 'connection')).length
  exercise(g.play(event))
  assert.equal(g.runner.credits, 2 + n - event.card.cost! - 1)
  exercise(g.trash(add(g, contact.id)))
  exercise(g.draw('runner', 2))
  exercise(g.trash(contact))
  assert.equal(g.runner.hand.length, 0)
})
