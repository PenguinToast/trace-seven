import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, identity, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, label, decline, choose, proceed, answer, attack, finish, start, withCorpCard, rezRoot, use, during } from './roots.ts'

for (const id of ['aggressive_secretary', 'allele_repression', 'cerebral_overwriter', 'charlotte_cacador',
  'chekist_scion', 'clearinghouse', 'contract_killer', 'drago_ivanov', 'expose', 'false_flag', 'gene_splicer',
  'ghost_branch', 'grndl_refinery', 'haas_arcology_ai', 'idiosyncresis', 'neurostasis', 'ngo_front', 'plan_b',
  'project_junebug', 'reversed_accounts', 'ronin', 'shattered_remains', 'test_ground', 'thomas_haas',
  'toshiyuki_sakai', 'ubiquitous_vig', 'urtica_cipher'])
  test(id + ' can be advanced without revealing the asset', () => {
    const g = fixture(true), root = install(g, id, 'new')
    start(g)
    assert.ok(actions(g).some(a => a.kind === 'advance' && a.card === root.uid))
    choose(g, a => a.kind === 'advance' && a.card === root.uid)
    finish(g)
    assert.deepEqual([root.counters.advancement, g.corp.clicks, g.corp.credits], [1, 2, 4])
    assert.ok(!JSON.stringify(g.project('runner')).includes(root.card.title))
    if (id === 'haas_arcology_ai') {
      rezRoot(g, root)
      finish(g)
      assert.ok(!actions(g).some(a => a.kind === 'advance' && a.card === root.uid))
    }
  })

for (const id of ['behold', 'breached_dome', 'byte', 'esca', 'honeyfarm', 'news_team',
  'nightmare_archive', 'shock', 'snare', 'space_camp', 'pad_campaign'])
  test(id + ' access from R&D respects printed visibility for both seats and spectators', () => {
    const g = fixture(true), root = add(g, id, 'deck')
    install(g, 'ice_wall', 'hq')
    g.active = 'runner'
    start(g)
    choose(g, a => a.kind === 'run' && a.server === 'rd')
    if (['behold', 'byte', 'snare', 'space_camp'].includes(id)) answer(g, root, decline)
    if (id === 'news_team' || id === 'nightmare_archive') {
      proceed(g)
      assert.ok(g.frame().spectator!.log.some(line => line.includes(root.card.title)))
      answer(g, root, label(/tag|damage/i))
    }
    finish(g)
    const frame = g.frame(), seen = (line: string) => line.includes(root.card.title)
    assert.ok(frame.runner.log.some(seen))
    for (const view of [frame.corp, frame.spectator!]) assert.equal(view.log.some(seen), id !== 'pad_campaign')
  })

for (const [id, side, clicks, size] of [
  ['chairman_hiro', 'runner', 4, 3], ['victoria_jenkins', 'runner', 3, 5], ['director_haas', 'corp', 4, 5],
  ['cybernetics_court', 'corp', 3, 9], ['mental_health_clinic', 'runner', 4, 6], ['dr_vientiane_keeling', 'runner', 4, 4],
] as const) test(id + ' changes the allotted clicks or hand size for the correct seat', () => {
  const g = fixture(true)
  live(g, id)
  g.active = side
  start(g)
  assert.equal(g[side].clicks, clicks)
  assert.equal(g.handSize(side), size)
  const count = g[side].hand.length
  for (let i = 0; i < clicks; i++) choose(g, a => a.kind === 'credit')
  choose(g, a => a.kind === 'end-turn')
  assert.equal(g.decisionState().choice.choose === 'discard-to-hand-size', count > size)
})

test('Jeeves refunds the third credit action once', () => {
  const g = withCorpCard('jeeves_model_bioroids')
  live(g, 'jeeves_model_bioroids')
  start(g)
  for (const left of [2, 1, 1, 0]) {
    choose(g, a => a.kind === 'credit')
    assert.equal(g.corp.clicks, left)
  }
  assert.equal(g.corp.credits, 9)
})

test('Genetics Pavilion limits a three-card Diesel to two cards', () => {
  const g = fixture(true), event = add(g, 'diesel')
  live(g, 'genetics_pavilion')
  g.active = 'runner'
  start(g)
  choose(g, target(event))
  finish(g)
  assert.equal(g.runner.hand.length, 7)
})

test('Student Loans charges two more to play a second Sure Gamble', () => {
  const g = fixture(true), event = add(g, 'sure_gamble')
  live(g, 'student_loans')
  add(g, 'sure_gamble', 'discard')
  g.runner.credits = 7
  g.active = 'runner'
  start(g)
  choose(g, target(event))
  finish(g)
  assert.deepEqual([event.zone, g.runner.credits], ['discard', 9])
})

test('Synchrocyclotron waives only the first Double operation’s additional click', () => {
  const g = fixture(true)
  live(g, 'synchrocyclotron')
  const first = add(g, 'blue_level_clearance'), second = add(g, 'blue_level_clearance')
  start(g)
  choose(g, target(first))
  assert.equal(g.corp.clicks, 2)
  choose(g, target(second))
  assert.equal(g.corp.clicks, 0)
})

test('The Board discounts a stolen agenda until the Runner trashes it', () => {
  const g = fixture(true), root = live(g, 'the_board'), agenda = install(g, 'project_atlas', 'new')
  g.runner.credits = 20
  attack(g, agenda)
  during(g, a => a.access === 'steal')
  finish(g)
  assert.equal(g.runner.points, 1)
  choose(g, a => a.kind === 'run' && a.server === root.server)
  during(g, a => a.access === 'trash')
  finish(g)
  assert.equal(g.runner.points, 4)
})

test('Magistrate charges for a steal even at a different server', () => {
  const g = fixture(true), agenda = install(g, 'project_atlas', 'new')
  live(g, 'magistrate_revontulet')
  attack(g, agenda)
  during(g, a => a.access === 'steal')
  finish(g)
  assert.deepEqual([g.runner.points, g.runner.credits], [2, 2])
})

test('Daily Quest cannot be rezzed during a run on its server', () => {
  const g = fixture(true), root = install(g, 'daily_quest', 'new')
  install(g, 'ice_wall', root.server)
  g.corp.credits = 20
  g.apply('corp', 'stop/approach-ice/always')
  attack(g, root)
  while (!actions(g).some(a => a.kind === 'rez')) choose(g, a => a.kind === 'continue')
  assert.ok(!actions(g).some(target(root)))
  finish(g)
  assert.ok(!root.rezzed)
})

test('Franchise City publicly reveals an agenda in R&D before the Runner steals it', () => {
  const g = fixture(true), agenda = add(g, 'project_atlas', 'deck')
  live(g, 'franchise_city')
  g.active = 'runner'
  start(g)
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  proceed(g)
  assert.equal(g.corp.points, 1)
  assert.ok(g.frame().spectator!.log.some(line => line.includes(agenda.card.title)))
  choose(g, a => a.access === 'steal')
  finish(g)
  assert.equal(g.runner.points, 2)
})

test('Two simultaneous matching trashes from Fractal Threat Matrix charge Storgotic only once', () => {
  const g = fixture(true), tracker = live(g, 'storgotic_resonator'), root = live(g, 'fractal_threat_matrix')
  identity(g, 'rene_loup_arcemont_party_animal')
  const first = add(g, 'cleaver', 'deck'), second = add(g, 'cleaver', 'deck')
  const breaker = install(g, 'corroder')
  live(g, 'ice_wall', root.server)
  attack(g, root)
  during(g, a => a.card === breaker.uid && !!a.breakQuote)
  finish(g)
  assert.deepEqual([first.zone, second.zone, tracker.counters.power], ['discard', 'discard', 1])
})

test('Light the Fire trashes two cards but Hostile Architecture deals damage only once', () => {
  const g = fixture(true), root = install(g, 'pad_campaign', 'new')
  const grid = install(g, 'hokusai_grid', root.server)
  live(g, 'hostile_architecture')
  const fire = install(g, 'light_the_fire')
  g.active = 'runner'
  start(g)
  use(g, fire)
  choose(g, label(/Server 1/))
  finish(g)
  assert.deepEqual([root.zone, grid.zone, g.runner.core, g.runner.hand.length], ['discard', 'discard', 1, 2])
})
