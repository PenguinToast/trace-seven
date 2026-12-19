import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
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
const yes = (d: Decision) => (d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d))
import { run } from '../rulings/corpRulingsHelpers.ts'
import { purge } from '../../engine/purge.ts'
import { installFee } from '../../engine/installPlan.ts'
import { canRez } from '../../engine/rez.ts'

test('EMP blocks a second ice rez after activation, while Run Amok can trash a newly rezzed ice even on failure', () => {
  const g = runner()
  const a = install(g, 'ice_wall', 'rd'),
    b = install(g, 'ice_wall', 'hq')
  const emp = install(g, 'emp_device')
  run(g)
  use(g, emp)
  activate(g, a)
  assert.equal(canRez(g, b), false)
  g.run = undefined
  exercise(g.play(add(g, 'run_amok')), d => pick(d, 'HQ', /Rez Ice Wall/, b))
  assert.equal(b.zone, 'discard')
  assert.equal(a.zone, 'installed')
})
test('High Stakes Job allows only an unrezzed approach and pays on success', () => {
  const g = runner()
  install(g, 'ice_wall', 'rd')
  install(g, 'ice_wall', 'hq')
  const p = add(g, 'high_stakes_job'),
    start = g.runner.credits
  exercise(g.play(p), pass)
  assert.equal(g.runner.credits, start - p.card.cost! + 12)
})
test('Street Magic can fire End the run before a damaging subroutine', () => {
  const g = runner()
  install(g, 'street_magic')
  const t = install(g, 'wall_of_thorns', 'hq')
  activate(g, t)
  exercise(g.makeRun('hq'), d => (d.prompt === 'Choose a subroutine' ? pick(d, /End the run/) : pass(d)))
  assert.equal(g.winner, undefined)
  assert.ok(!g.flags.success)
})
test('Maya bottoms an accessed card and Jesminder prevents only the first tag in the run', () => {
  const g = runner()
  identity(g, 'jesminder_sareen_girl_behind_the_curtain')
  install(g, 'maya')
  run(g)
  const top = g.corp.deck[0]
  exercise(g.access(top), yes)
  assert.equal(g.corp.deck.at(-1), top)
  assert.equal(g.runner.tags, 0)
  exercise(g.tag(2))
  assert.equal(g.runner.tags, 2)
})
test('Panchatantra adds a subtype for the run, Nero can jack out and Reflection reveals HQ', () => {
  const g = runner(),
    p = install(g, 'panchatantra')
  const w = install(g, 'ice_wall', 'rd')
  activate(g, w)
  run(g).ice = w
  exercise(g.emit('encounter', w), d => pick(d, /bioroid/i))
  assert.equal(g.subtype(w, 'bioroid'), true)
  g.run = undefined
  assert.equal(g.subtype(w, 'bioroid'), false)
  exercise(g.trash(p))
  identity(g, 'nero_severn_information_broker')
  install(g, 'reflection')
  const t = install(g, 'shadow', 'hq')
  activate(g, t)
  add(g, 'hedge_fund')
  exercise(g.makeRun('hq'), yes)
  assert.ok(!g.flags['success:hq'])
})
test('Artist Colony searches after forfeiting and Chatterjee pays its accumulated discount', () => {
  const g = runner(),
    a = install(g, 'artist_colony')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  const u = add(g, 'chatterjee_university', 'deck')
  use(g, a, d => pick(d, u))
  assert.equal(u.zone, 'installed')
  assert.equal(g.runner.scored.length, 0)
  use(g, u)
  use(g, u)
  const t = add(g, 'corroder'),
    start = g.runner.credits
  use(g, u, pass, 1)
  assert.equal(t.zone, 'installed')
  assert.equal(start, g.runner.credits)
  assert.equal(u.counters.power, 1)
})
test('Diwan taxes the selected server until a purge and graffiti costs the Corp one point until purge', () => {
  const g = runner(),
    p = add(g, 'diwan')
  exercise(g.install(p), d => pick(d, 'R&D'))
  const w = add(g, 'ice_wall')
  assert.equal(installFee(g, w, 0, 'rd'), 1)
  assert.equal(installFee(g, w, 0, 'hq'), 0)
  const a = add(g, 'project_atlas')
  g.addToScore(a, 'corp')
  const q = add(g, 'political_graffiti')
  exercise(g.play(q), pass)
  assert.equal(q.host, a)
  assert.equal(g.corp.points, 1)
  exercise(purge(g), pass)
  assert.equal(g.corp.points, 2)
  assert.equal(p.zone, 'discard')
})
test('CBI Raid returns HQ to R&D in Corp order; Fear the Masses reveals extra copies', () => {
  const g = runner()
  const a = add(g, 'hedge_fund'),
    b = add(g, 'hostile_takeover')
  exercise(g.play(add(g, 'cbi_raid')), d => pick(d, a, b))
  assert.deepEqual(g.corp.deck.slice(0, 2), [a, b])
  const copy = add(g, 'fear_the_masses')
  exercise(g.play(add(g, 'fear_the_masses')), d => pick(d, copy))
  assert.equal(copy.zone, 'hand')
  assert.equal(b.zone, 'discard')
})
test('Information Sifting accesses the selected concealed pile', () => {
  const g = runner()
  const a = add(g, 'hostile_takeover')
  add(g, 'hedge_fund')
  exercise(g.play(add(g, 'information_sifting')), d => pick(d, a, /Finish|Decline|Stop/, /Pile 1/))
  assert.ok(g.runner.scored.includes(a))
  assert.equal(g.corp.hand.length, 1)
})
test('NetChip makes hosted program memory free and Bazaar only duplicates hardware from grip', () => {
  const g = runner()
  install(g, 'bazaar')
  const a = add(g, 'netchip'),
    b = add(g, 'netchip')
  exercise(g.install(a), d => pick(d, b))
  assert.equal(b.zone, 'installed')
  const t = add(g, 'corroder')
  exercise(g.install(t), d => pick(d, a, /NetChip/))
  assert.equal(t.host, a)
  assert.equal(g.memory(), 0)
})
test('Corporate Scandal qualifies Blackmail but does not place a bad publicity token', () => {
  const g = runner()
  exercise(g.play(add(g, 'corporate_scandal')))
  assert.equal(g.corp.badPub, 0)
  assert.equal(g.canPlay(add(g, 'blackmail')), true)
  exercise(g.play(add(g, 'freedom_through_equality')))
  exercise(g.access(add(g, 'hostile_takeover')))
  assert.equal(g.runner.points, 2)
})
test('Spy Camera orders cards, then Tech Trader earns a credit when it looks at R&D', () => {
  const g = runner()
  const a = install(g, 'spy_camera')
  install(g, 'spy_camera')
  install(g, 'tech_trader')
  const second = g.runner.deck[1]
  use(g, a, d => pick(d, second))
  assert.equal(g.runner.deck[0], second)
  const credits = g.runner.credits
  use(g, a, pass, 1)
  assert.equal(g.runner.credits, credits + 1)
})
test('Councilman locks out an asset and Political Operative trashes another rezzed asset', () => {
  const g = runner()
  install(g, 'councilman')
  const a = install(g, 'pad_campaign', 'new')
  exercise(g.rez(a), yes)
  assert.equal(a.rezzed, false)
  assert.equal(canRez(g, a), false)
  const b = install(g, 'pad_campaign', 'new')
  activate(g, b)
  g.flags['success:hq'] = 1
  const p = install(g, 'political_operative')
  const credits = g.runner.credits
  use(g, p)
  assert.equal(g.runner.credits, credits - b.card.trash!)
  assert.equal(b.zone, 'discard')
})
test('NRDB 123 · Making an Entrance trashes and arranges, then Exclusive Party counts only the heap', () => {
  const g = runner()
  const copy = add(g, 'exclusive_party', 'deck'),
    a = g.runner.deck[5]
  exercise(g.play(add(g, 'making_an_entrance')), d =>
    d.prompt === 'Trash' ? pick(d, copy, /Decline|Stop|Finish/) : pick(d, a),
  )
  assert.equal(copy.zone, 'discard')
  assert.equal(g.runner.deck[0], a)
  const credits = g.runner.credits
  exercise(g.play(add(g, 'exclusive_party')))
  assert.equal(g.runner.credits, credits + 1)
  assert.equal(a.zone, 'hand')
})
test('Patron replaces a breach and Bhagat trashes R&D at success', () => {
  const g = runner()
  install(g, 'bhagat')
  install(g, 'patron')
  const top = g.corp.deck[0]
  exercise(g.emit('turnStart'), d => pick(d, 'HQ'))
  exercise(g.makeRun('hq'), pass)
  assert.equal(top.zone, 'discard')
  assert.equal(g.runner.hand.length, 2)
})
test('Slums removes a card without trashing, and the Turning Wheel adds an R&D access', () => {
  const g = runner()
  install(g, 'salsette_slums')
  const t = add(g, 'pad_campaign', 'deck')
  exercise(g.access(t), d => pick(d, /Remove from game/))
  assert.ok(t.marks.removed)
  assert.ok(!g.corp.discard.includes(t))
  const wheel = install(g, 'the_turning_wheel')
  exercise(g.makeRun('hq'), pass)
  exercise(g.makeRun('hq'), pass)
  assert.equal(wheel.counters.power, 2)
  run(g)
  use(g, wheel, d => pick(d, 'R&D'))
  exercise(g.breach('rd'), pass)
  assert.equal(g.run!.accessed, 2)
})
test('Noble Path trashes the grip and Out of the Ashes leaves the heap for a second run', () => {
  const g = runner()
  const ash = add(g, 'out_of_the_ashes')
  exercise(g.play(add(g, 'the_noble_path')), pass)
  assert.equal(ash.zone, 'discard')
  exercise(g.emit('turnStart'), yes)
  assert.ok(ash.marks.removed)
  assert.equal(g.flags.success, 2)
})
test('Chela offers Corp forfeit to prevent scoring', () => {
  for (const cancel of [false, true]) {
    const g = runner(),
      a = add(g, 'hostile_takeover'),
      b = add(g, 'hostile_takeover')
    g.addToScore(a, 'runner')
    g.addToScore(b, 'corp')
    const p = install(g, 'liberated_chela')
    g.runner.clicks = 5
    use(g, p, d => (d.side === 'corp' && !cancel ? pass(d) : pick(d, b)))
    g.check()
    assert.equal(g.runner.points, cancel ? 0 : 2)
    assert.equal(g.corp.points, cancel ? 0 : 1)
  }
})
test('Rebirth changes only to another identity of the same faction', () => {
  const g = runner()
  const p = add(g, 'rebirth')
  exercise(g.play(p), d => pick(d, /Gabriel/))
  assert.ok(p.marks.removed)
  assert.equal(g.runner.identity.id, 'gabriel_santiago_consummate_professional')
})
test('The Black File delays a points victory for three Runner turn starts', () => {
  const g = runner()
  const p = install(g, 'the_black_file')
  g.corp.extraPoints = 7
  g.check()
  exercise(g.emit('turnStart'))
  exercise(g.emit('turnStart'))
  assert.equal(g.winner, undefined)
  assert.throws(
    () => exercise(g.emit('turnStart')),
    () => g.winCondition === 'points',
  )
  assert.ok(p.marks.removed)
})
test('Price of Freedom consumes a connection and Rigged Results bypasses the target on an incorrect guess', () => {
  const g = runner()
  const t = install(g, 'tech_trader')
  exercise(g.play(add(g, 'the_price_of_freedom')), pass)
  assert.equal(t.zone, 'discard')
  assert.equal(g.flags.cannotAdvanceNext, 1)
  const a = install(g, 'ice_wall', 'hq')
  activate(g, a)
  exercise(g.play(add(g, 'rigged_results')), d => (d.prompt === 'Guess the secret bid' ? 2 : pass(d)))
  assert.equal(g.flags['success:hq'], 1)
})
test('Sports Hopper is a trash ability, the Temple stores clicks and Emptied Mind requires an empty grip', () => {
  const g = runner(),
    hopper = install(g, 'sports_hopper'),
    temple = install(g, 'temple_of_the_liberated_mind')
  install(g, 'emptied_mind')
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.clicks, 5)
  use(g, temple)
  use(g, temple, pass, 1)
  assert.equal(g.runner.clicks, 5)
  use(g, hopper)
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.clicks, 5)
  assert.equal(g.runner.hand.length, 3)
})

test('Councilman rechecks its payment after Spark takes a credit for the same rez', () => {
  for (const reserve of [2, 3]) {
    const g = runner()
    identity(g, 'spark_agency_worldswide_reach')
    g.active = 'corp'
    const p = install(g, 'councilman')
    const ad = install(g, 'pad_campaign', 'new')
    g.runner.credits = reserve
    exercise(g.rez(ad), yes)
    assert.equal(ad.rezzed, reserve === 2)
    assert.equal(p.zone, reserve === 2 ? 'installed' : 'discard')
    assert.equal(g.runner.credits, reserve === 2 ? 1 : 0)
  }
})
