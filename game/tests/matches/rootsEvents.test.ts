import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { target, mode, label, decline, choose, answer, attack, finish, withCorpCard, rezRoot, use, during, start } from './roots.ts'

for (const id of ['amani_senai', 'amaze_amusements', 'franchise_city', 'perfect_recall',
  'phat_gioan_baotixita', 'the_red_room', 'tucana', 'vera_ivanovna_shuyskaya'])
  test(id + ' responds to the stolen copy and remembers its server', () => {
    const g = fixture(true), root = live(g, id, id === 'the_red_room' ? 'hq' : 'new')
    const same = root.card.type === 'upgrade' && id !== 'the_red_room'
    const agenda = install(g, 'project_atlas', same ? root.server : 'new')
    install(g, 'cleaver')
    if (id === 'phat_gioan_baotixita') root.counters.power = 2
    attack(g, agenda)
    if (same) during(g, target(agenda))
    during(g, a => a.access === 'steal')
    if (['amani_senai', 'vera_ivanovna_shuyskaya', 'tucana'].includes(id)) answer(g, root, decline)
    if (id === 'phat_gioan_baotixita') answer(g, root, mode(1))
    finish(g)
    assert.equal(g.runner.points, 2)
    assert.equal(g.runner.tags, id === 'amaze_amusements' ? 2 : 0)
    assert.equal(g.corp.points, +(id === 'franchise_city'))
    assert.equal(g.runner.hand.length, id === 'phat_gioan_baotixita' ? 3 : 5)
    if (id === 'perfect_recall' || id === 'the_red_room')
      assert.equal(root.counters.power, id === 'perfect_recall' ? 2 : 1)
  })

for (const id of ['perfect_recall', 'djupstad_grid', 'magistrate_revontulet', 'the_red_room', 'team_sponsorship', 'the_powers_that_be'])
  test(id + ' resolves its score ability after the Corp scores', () => {
    const g = fixture(true), root = live(g, id, id === 'the_red_room' ? 'hq' : 'new')
    const agenda = install(g, 'priority_requisition', ['djupstad_grid', 'perfect_recall'].includes(id) ? root.server : 'new')
    const pad = add(g, 'pad_campaign', 'discard')
    agenda.counters.advancement = 5
    start(g)
    choose(g, a => a.kind === 'score' && a.card === agenda.uid)
    if (g.decisionState().choice.choose === 'trigger-order') choose(g, target(agenda))
    const free = id === 'team_sponsorship' || id === 'the_powers_that_be'
    if (free) {
      choose(g, target(pad))
      if (actions(g).some(label(/^New remote/))) choose(g, label(/^New remote/))
    }
    finish(g)
    assert.equal(g.corp.points, 3)
    assert.equal(pad.zone, free ? 'installed' : 'discard')
    if (id === 'perfect_recall') assert.equal(root.counters.power, 2)
    if (id === 'djupstad_grid') assert.equal(g.runner.core, 1)
    if (id === 'the_red_room') assert.equal(root.counters.power, 1)
    if (id === 'magistrate_revontulet') assert.equal(g.runner.credits, 2)
  })

test('Oberth places a second counter on the first advance only', () => {
  const g = fixture(true)
  g.move(add(g, 'project_atlas'), 'scored')
  const root = live(g, 'oberth_protocol'), agenda = install(g, 'project_atlas', root.server)
  start(g)
  for (const value of [2, 3]) {
    choose(g, a => a.kind === 'advance' && a.card === agenda.uid)
    assert.equal(agenda.counters.advancement, value)
  }
})

for (const id of ['estelle_moon', 'alix_t4lb07', 'server_diagnostics', 'turtlebacks'])
  test(id + ' responds to an install made with a click', () => {
    const g = withCorpCard(id), root = live(g, id)
    const card = add(g, id === 'server_diagnostics' ? 'ice_wall' : 'pad_campaign')
    start(g)
    const before = g.corp.credits
    choose(g, a => a.server === 'new' && a.card === card.uid)
    finish(g)
    assert.equal(card.zone, 'installed')
    if (id === 'estelle_moon' || id === 'alix_t4lb07') {
      assert.equal(root.counters.power, 1)
      use(g, root)
      finish(g)
      assert.deepEqual([root.zone, g.corp.credits, g.corp.hand.length],
        ['discard', before + 2, id === 'estelle_moon' ? 7 : 6])
    } else if (id === 'turtlebacks') assert.equal(g.corp.credits, before + 1)
    else assert.equal(root.zone, 'discard')
  })

for (const id of ['traffic_analyzer', 'cybersand_harvester', 'working_prototype', 'lakshmi_smartfabrics'])
  test(id + ' responds to the paid rez of protecting ice', () => {
    const g = fixture(true), root = live(g, id), ice = install(g, 'ice_wall', root.server)
    const count = root.counters.power || 0
    attack(g, root)
    during(g, a => a.kind === 'rez' && a.card === ice.uid)
    finish(g)
    if (id === 'cybersand_harvester') assert.equal(root.counters.credit, 2)
    if (id === 'traffic_analyzer') assert.equal(g.corp.credits, 5)
    if (['working_prototype', 'lakshmi_smartfabrics'].includes(id)) assert.equal(root.counters.power, count + 1)
  })

test('Indian Union Stock Exchange rewards both rezzing and playing out of faction', () => {
  const g = fixture(true), root = install(g, 'indian_union_stock_exchange', 'new')
  const play = add(g, 'beanstalk_royalties')
  g.corp.credits = 20
  start(g)
  rezRoot(g, root)
  finish(g)
  const credits = g.corp.credits
  assert.equal(credits, 21 - Number(root.card.cost))
  choose(g, target(play))
  finish(g)
  assert.equal(g.corp.credits, credits + 4)
})
