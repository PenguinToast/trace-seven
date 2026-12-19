import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { advanceReason } from '../../engine/actions.ts'
import { cardSets, cards, validate, workshopCards } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { resolvePrinting } from '../../ui/deckPrintings.ts'
import { add, agenda, exercise, fixture, install, live, pick, run, scored, step, use } from '../rulings/corpRulingsHelpers.ts'

test('The original faction decks resolve core reprints and are restricted to Unlimited', () => {
  for (const [id, deck] of Object.entries(library)) if (id.startsWith('original-')) {
    assert.deepEqual(validate(deck), [])
    assert.ok(validate({ ...deck, format: 'open' }).length)
    for (const key of [deck.identity, ...Object.keys(deck.cards)])
      assert.ok(cardSets(cards[key]).includes('core_set'))
  }
  assert.equal(resolvePrinting('01050'), cards.sure_gamble)
  assert.equal(resolvePrinting('01001'), cards.noise_hacker_extraordinaire)
  for (const c of Object.values(workshopCards)) if (!registry[c.id])
    assert.equal(resolvePrinting(c.code), undefined)
  const d = library['original-haas-bioroid']
  assert.ok(validate({ ...d, identity: 'custom_biotics_engineered_for_success',
    cards: { ...d.cards, snare: 1 } }).some(s => s.includes('Snare!')))
})

test('The pet project installs from both piles into one new server and ignores the second ice cost', () => {
  const g = fixture(), p = agenda(g,'director_haas_pet_project')
  const targets = [add(g,'ice_wall'),add(g,'tollbooth','discard'),add(g,'adonis_campaign')]
  g.corp.credits = 0
  exercise(g.score(p), d => pick(d, ...targets.filter(t => t.zone !== 'installed'), 'Decline'))
  assert.ok(targets.every(t => t.zone === 'installed' && t.server === targets[0].server))
  assert.equal(g.corp.credits,0)
})

test('Committee purchases extra clicks but forbids advancing, while placement still works', () => {
  const g = fixture(), p = agenda(g,'efficiency_committee')
  exercise(g.score(p))
  g.corp.clicks = 2
  use(g,p)
  assert.equal(g.corp.clicks,3)
  assert.equal(p.counters.agenda,2)
  const t = install(g,'ice_wall','rd')
  assert.ok(advanceReason(g,t))
  g.placeAdvancement(t,1,p)
  assert.equal(t.counters.advancement,1)
})

test('Wotan appends an end to the approached bioroid and Predictions locks only the chosen subtype', () => {
  const g = fixture(), p = scored(g,'project_wotan',3), ice = live(g,'heimdall_1_0','rd')
  const prediction = agenda(g,'unorthodox_predictions')
  exercise(g.score(prediction), d => pick(d,/barrier/i))
  assert.equal(g.mod('preventBreak',ice),1)
  const r = run(g)
  r.ice = ice
  r.phase = 'approach-ice'
  const before = g.subs(ice).length
  const options = registry[p.id].abilities!(g,p,'corp','approach-ice')
  exercise(options[0].exec!())
  assert.equal(g.subs(ice).length,before+1)
  g.run = undefined
  assert.equal(g.subs(ice).length,before)
})

test('Cleaners amplifies Corp meat damage. Sentinel responds once per core damage batch', () => {
  const g = fixture()
  scored(g,'the_cleaners')
  const sentinel = scored(g,'sentinel_defense_program')
  while (g.runner.hand.length < 9) add(g,'sure_gamble')
  const before = g.runner.hand.length
  exercise(g.damage(2,'core',sentinel))
  assert.equal(g.runner.hand.length,before-3)
  exercise(registry.vulcan_coverup.score!(g,add(g,'vulcan_coverup')))
  assert.equal(g.runner.hand.length,before-6)
})

test('Profits, retirement and the NAPD advancement requirement follow actual publicity', () => {
  const g = fixture(), p = agenda(g,'profiteering')
  const before = g.corp.credits
  exercise(g.score(p), d => d.options.length-1)
  assert.equal(g.corp.badPub,3)
  assert.equal(g.corp.credits,before+15)
  const napd = agenda(g,'napd_contract')
  assert.equal(g.advancement(napd),7)
  exercise(g.score(agenda(g,'veterans_program')),d => d.options.length-1)
  exercise(g.score(agenda(g,'clone_retirement')),d => d.options.length-1)
  assert.equal(g.advancement(napd),4)
  assert.equal(registry[napd.id].stealFee!(g,napd),4)
})

test('Scored economy actions pay clicks and counters, with bad publicity only on fracking', () => {
  const g = fixture(), fracking = scored(g,'geothermal_fracking',2), gila = scored(g,'gila_hands_arcology')
  const before = g.corp.credits
  g.corp.clicks = 3
  use(g,gila)
  use(g,fracking)
  assert.equal(g.corp.clicks,0)
  assert.equal(fracking.counters.agenda,1)
  assert.equal(g.corp.badPub,1)
  assert.equal(g.corp.credits,before+10)
})

test('Access tags make Market Research worth another point', () => {
  const g = fixture()
  run(g)
  exercise(g.access(add(g,'tgtbt','deck')))
  assert.equal(g.runner.tags,1)
  g.run = undefined
  const p = agenda(g,'market_research')
  exercise(g.score(p))
  assert.equal(g.mod('points',p),1)
})

test('Ares removes excess targets and Character Assassination trashes a resource without a tag', () => {
  const g = fixture(), a = install(g,'access_to_globalsec'), b = install(g,'armitage_codebusting')
  const p = agenda(g,'project_ares')
  p.counters.advancement = 5
  exercise(g.score(p),d => pick(d,a))
  assert.equal(a.zone,'discard')
  assert.equal(g.corp.badPub,1)
  exercise(g.score(agenda(g,'character_assassination')),d => pick(d,b))
  assert.equal(b.zone,'discard')
})

test('Pet Project keeps the new server while the Corp resolves the ice install', () => {
  const g = fixture()
  const p = agenda(g, 'director_haas_pet_project')
  const a = add(g, 'ice_wall'), b = add(g, 'tollbooth', 'discard')
  step(g, 'keep')
  step(g, 'keep')
  for (let i = 0; i < 10 && !g.project('corp').actions.some(o => o.kind === 'score'); i++) step(g, 'continue')
  step(g, 'score', p)
  for (let i = 0; i < 12 && b.zone !== 'installed'; i++) {
    const view = g.project(g.actingSeat)
    const wanted = a.zone === 'installed' ? b : a
    const action = view.actions.find(o => o.card === wanted.uid) ??
      view.actions.find(o => o.mode === 'decline' || o.kind === 'continue') ?? view.actions[0]
    g.apply(view.side, action.key)
  }
  assert.equal(a.zone, 'installed')
  assert.equal(b.server, a.server)
})
