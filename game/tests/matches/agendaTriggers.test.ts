import test from 'node:test'
import assert from 'node:assert/strict'
import { type Match } from '../../engine.ts'
import { add, agenda, board, install, scored as held, start } from '../rulings/legacyBoardHelpers.ts'
import { corp, runner, table, score, choose, root, hq, bank, publicity, grip, tags, scored, active, proceed, run, access, steal, observer, endTurn, until, duringRun } from './agenda.ts'

test('Two Salvo Testing copies can both decline the same score', () => {
  const g = board()
  g.active = 'corp'
  g.goal = 7
  const first = agenda(g, 'salvo_testing')
  const pending = agenda(g, 'salvo_testing')
  add(g, 'sure_gamble')
  start(g)
  choose(g, a => a.card === first.uid && a.kind === 'score', false)
  choose(g, a => a.card === pending.uid && a.kind === 'score', 'skip-window')
  assert.equal(g.runner.core, 0)
  assert.equal(g.decisionState().choice.choose, 'action')
})

test('Aggressive Trendsetting and Better Citizen respond to the first eligible Runner action', () => {
  for (const yes of [false, true]) {
    const g = run(observer('aggressive_trendsetting'), 'remote1')
    choose(g, a => a.access === 'trash', yes)
    assert.equal(g.runner.clicks, yes ? 1 : 2)
    assert.equal(g.flags.nextClicks || 0, yes ? 0 : 1)
    const better = observer('better_citizen_program', { runner: { ...runner, hand: ['mimic'] } })
    choose(better, 'mimic', yes)
    assert.equal(tags(better), yes ? 3 : 2)
  }
})
test('Sacrifice Zone Expansion can spend its advancement to punish success elsewhere', () => {
  const id = 'sacrifice_zone_expansion'
  for (const yes of [false, true]) {
    const g = table('runner', { servers: [{ id: 'remote1', root: [{ id, counters: { advancement: 1 } }] }] })
    choose(run(g, 'rd'), yes)
    assert.equal(grip(g), yes ? 4 : 5)
    assert.equal(root(g, id).counters.advancement, yes ? 0 : 1)
  }
})

for (const id of ['embedded_reporting', 'sericulture_expansion', 'project_ingatan', 'off_the_books']) {
  test(id + ' can decline spending a counter alone or together with a second copy', () => {
    for (const copies of [1, 2]) {
      const g = board()
      g.active = 'corp'
      g.goal = 7
      install(g, 'ice_wall', 'hq')
      add(g, 'pad_campaign', 'discard')
      for (let n = 0; n < copies; n++) held(g, id, 1)
      start(g)
      endTurn(g)
      choose(g, copies === 1 ? false : 'skip-window')
      assert.equal(g.active, 'runner')
      assert.ok(g.corp.scored.every(t => t.counters.agenda === 1))
    }
  })
}
test('End-of-turn searches can find a card, install it, take it into HQ or shuffle only', () => {
  for (const installCard of [false, true]) {
    const books = endTurn(score('off_the_books'))
    choose(books, true)
    assert.equal(books.corp.scored[1].counters.agenda, 0)
    choose(books, 'ice_wall')
    assert.equal(books.project('corp').focus?.id, 'ice_wall')
    choose(books, installCard)
    if (installCard) choose(books, 'rd')
    assert.equal(hq(books), installCard ? 3 : 4)
    assert.equal(!!root(books, 'ice_wall'), installCard)
    const reporting = endTurn(score('embedded_reporting', { corp: { ...corp, deck: [...corp.deck!, 'neural_emp'] } }))
    choose(reporting, true)
    assert.equal(reporting.corp.scored[1].counters.agenda, 1)
    choose(reporting, installCard ? 'neural_emp' : 'decline')
    const reveal = reporting.project('runner').events!.find(e => e.kind === 'reveal')
    assert.deepEqual(reveal?.ids, installCard ? ['neural_emp'] : undefined)
    if (installCard) assert.equal(reporting.corp.deck[0].id, 'neural_emp')
  }
  const g = choose(endTurn(score('sericulture_expansion')), true)
  assert.equal(g.corp.scored[1].counters.agenda, 0)
  choose(g, 'pad_campaign')
  assert.equal(root(g, 'pad_campaign').counters.advancement, 2)
})

test('The Corp can use or save a Voting Machine counter before the Runner takes a click', () => {
  for (const yes of [false, true]) {
    const g = endTurn(score('voting_machine_initiative'))
    proceed(choose(g, yes))
    assert.equal(g.corp.scored[1].counters.agenda, yes ? 2 : 3)
    assert.equal(g.runner.clicks, yes ? 3 : 4)
  }
})
test('Reboot Flood can stay in HQ or resolve the delayed draw and income', () => {
  for (const yes of [false, true]) {
    const g = table('corp', { rig: [], corp: { ...corp, hand: ['reboot_flood_the_zone'] } })
    choose(endTurn(g), yes)
    const credits = bank(g)
    endTurn(proceed(g))
    assert.equal(bank(g), credits + (yes ? 2 : 0))
  }
})
test('Corp turn-start agendas retain both branches through the mandatory draw', () => {
  for (const yes of [false, true]) {
    const gallop = table('runner', { rig: [], servers: [{ id: 'remote1', root: ['reboot_gish_gallop'] }] })
    choose(endTurn(gallop), yes)
    assert.equal(scored(gallop), yes ? 2 : 1)
    const shared = observer('reboot_zero_waste_agrefineries', { servers: [] })
    choose(endTurn(shared), yes)
    assert.equal(grip(shared), yes ? 6 : 5)
    assert.equal(bank(shared), yes ? 21 : 20)
    const ssl = observer('ssl_endorsement', { servers: [] })
    ssl.corp.scored[0].counters.credit = 9
    choose(endTurn(ssl), yes)
    assert.equal(bank(ssl), yes ? 23 : 20)
    assert.equal(ssl.corp.scored[0].counters.credit, yes ? 6 : 9)
    for (const id of ['hades_fragment', 'reboot_hades_fragment']) {
      const g = endTurn(observer(id, { servers: [] }))
      choose(g, yes ? 'pad_campaign' : 'decline')
      if (g.decisionState().choice.card === id) choose(g, 'decline')
      assert.equal(g.corp.discard.length, yes ? 3 : 4)
      if (yes) assert.equal(g.corp.deck.at(-1)!.id, 'pad_campaign')
    }
  }
})
test('Oskoreia taxes runs on the chosen server with either clicks or credits', () => {
  for (const dest of ['rd', 'hq', 'archives']) {
    const g = choose(score('reboot_project_oskoreia', { rig: [] }), dest)
    assert.equal(g.corp.scored[1].marks['server:' + dest], 1)
    endTurn(g)
    const spendClick = dest === 'rd'
    choose(run(g, dest), spendClick ? 'click' : 'lose')
    assert.equal(g.runner.clicks, spendClick ? 2 : 3)
    assert.equal(g.runner.credits, spendClick ? 12 : 9)
  }
})

test('Oskoreia distinguishes two occupied remotes across a turn and two runs', () => {
  for (const dest of ['remote2', 'remote3']) {
    const other = dest === 'remote2' ? 'remote3' : 'remote2'
    const g = score('reboot_project_oskoreia', {
      rig: [], servers: [{ id: 'remote3', root: [{ id: 'pad_campaign', rezzed: true }] }],
    })
    choose(g, dest)
    assert.equal(g.corp.scored[1].marks['server:' + dest], 1)
    endTurn(g)
    choose(run(g, other), a => a.access === 'leave')
    assert.equal(g.runner.credits, 12)
    assert.equal(g.runner.clicks, 3)
    choose(run(g, dest), 'lose')
    assert.equal(g.runner.credits, 9)
    assert.equal(g.runner.clicks, 2)
  }
})

test('Further agenda choices resolve to R&D, HQ, or the chosen server', () => {
  const sermon = choose(active('flower_sermon'), 'pad_campaign')
  assert.equal(sermon.corp.deck[0].id, 'pad_campaign')
  assert.equal(hq(sermon), 4)
  const j = endTurn(score('jumon', { servers: [{ id: 'remote3', root: ['hostile_takeover'] }] }))
  choose(j, 'hostile_takeover')
  assert.equal(root(j, 'hostile_takeover').counters.advancement, 2)
  const books = choose(endTurn(score('off_the_books')), true, 'hedge_fund')
  assert.equal(hq(books), 4)
  assert.ok(books.corp.hand.some(t => t.id === 'hedge_fund'))
  const archives = choose(endTurn(score('project_ingatan')), true)
  assert.equal(archives.corp.scored[1].counters.agenda, 0)
  choose(archives, 'ice_wall', 'rd')
  assert.equal(root(archives, 'ice_wall').server, 'rd')
  const yagi = choose(duringRun('project_yagi_uda'), 'neural_katana', 'enigma', false)
  assert.equal(yagi.run?.server, 'rd')
  assert.equal(root(yagi, 'enigma').server, 'rd')
})

test('Turn transitions retain expiring tags, income and delayed damage', () => {
  for (const id of ['breaking_news', 'reboot_breaking_news']) {
    const g = score(id)
    assert.equal(tags(g), id === 'breaking_news' ? 4 : 3)
    assert.equal(tags(endTurn(g)), 2)
  }
  const witch = score('witch_hunt')
  assert.equal(publicity(witch), 3)
  assert.equal(tags(endTurn(witch)), 3)
  const sales = score('corporate_sales_team')
  assert.equal(sales.corp.scored[1].counters.credit, 10)
  assert.equal(endTurn(sales).corp.scored[1].counters.credit, 9)
  assert.equal(grip(endTurn(score('viral_weaponization'))), 0)
  assert.equal(grip(endTurn(observer('crisis_management', { servers: [] }))), 4)
  const camb = table('corp', { servers: [{ id: 'remote1', root: [
    { id: 'reboot_project_camb', counters: { advancement: 2 } },
  ] }] })
  camb.corp.badPub = 1
  endTurn(camb)
  assert.equal(root(camb, 'reboot_project_camb').counters.advancement, 3)
  assert.equal(publicity(camb), 0)
  assert.equal(bank(camb), 24)
  const chronal = steal(access('melies_city_luxury_line', ['reboot_chronal_retrofitting']))
  assert.equal(endTurn(chronal).corp.clicks, 4)
})

test('Renovation thresholds and the once-per-turn income check count the latest advance', () => {
  for (const [id, initial, effect, first, second] of [
    ['oaktown_renovation', 3, bank, 21, 23],
    ['underway_renovation', 2, (g: Match) => g.runner.deck.length, 4, 2],
    ['sacrifice_zone_expansion', 0, bank, 22, 21],
  ] as const) {
    const g = table('corp', { servers: [{ id: 'remote1', root: [{ id, counters: { advancement: initial } }] }] })
    for (const expected of [first, second]) {
      choose(g, a => a.id === id && a.kind === 'advance')
      assert.equal(effect(g), expected)
    }
  }
})
test('AR-Enhanced Security tags the Runner for trashing a Corp asset', () => {
  const g = run(observer('ar_enhanced_security'), 'remote1')
  choose(g, a => a.access === 'trash')
  assert.equal(tags(g), 3)
})
test('Personality Profiles sees both a stack search and a heap install', () => {
  for (const heap of [false, true]) {
    const event = heap ? 'test_run' : 'special_order'
    const g = observer('personality_profiles', { runner: {
      ...runner, hand: [event, 'sure_gamble', 'diesel'], deck: ['mimic', 'yog_0'], discard: ['yog_0'],
    } })
    choose(g, event)
    if (heap) choose(g, a => /heap/i.test(a.label))
    if (g.decisionState().choice.choose !== 'action') choose(g, heap ? 'yog_0' : 'mimic')
    assert.equal(g.runner.discard.length, heap ? 2 : 3)
    assert.equal(grip(g), heap ? 1 : 2)
  }
})
test('Greenmail pays again when forfeited for Archer', () => {
  const g = score('greenmail', { servers: [{ id: 'rd', ice: [{ id: 'archer', rezzed: false }] }] })
  endTurn(g)
  const before = bank(g)
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  until(g, a => a.kind === 'rez' && a.id === 'archer')
  choose(g, 'greenmail')
  assert.equal(scored(g), 1)
  assert.equal(bank(g), before)
})
