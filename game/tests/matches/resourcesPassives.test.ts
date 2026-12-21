import assert from 'node:assert/strict'
import test from 'node:test'
import { move, actions } from './driver.ts'
import { deal, ready, act, run, until, corpReady, remote, installed, rezIce, endRunner, pick } from './resourceBoard.ts'

test('Both players receive Akshara’s click, and repeated Genetics refund both lost clicks', () => {
  const g = deal([
    'akshara_sareen',
    'adjusted_chronotype',
    'gene_conditioning_shoppe',
    'wyldside',
    'beach_party',
    'public_sympathy',
  ])
  corpReady(g)
  assert.equal(g.corp.clicks, 4)
  ready(g)
  assert.equal(g.runner.clicks, 5)
  assert.equal(g.runner.hand.length, 7)
  assert.equal(g.handSize('runner'), 12)
})

test('Laguna adds to basic draws while Symmetrical Visage and Verbal Plasticity improve only the first', () => {
  const g = deal(['symmetrical_visage', 'verbal_plasticity', 'laguna_velasco_district'])
  ready(g)
  move(g, a => a.kind === 'draw')
  assert.equal(g.runner.hand.length, 8)
  move(g, a => a.kind === 'draw')
  assert.equal(g.runner.hand.length, 10)
  assert.equal(g.runner.credits, 21)
})

test('Donut taxes the Corp operation and the Runner event', () => {
  const g = deal(['donut_taganes'], [], { corp: { credits: 6 } })
  corpReady(g)
  move(g, a => a.kind === 'play' && a.id === 'hedge_fund')
  assert.equal(g.corp.credits, 9)
  act(g, 'sure_gamble', 'play')
  assert.equal(g.runner.credits, 23)
})

test('Inside Man funds a cybernetic install and Chrome Parlor prevents its damage', () => {
  const g = deal(['inside_man', 'chrome_parlor'], ['brain_cage'])
  act(g, 'brain_cage', 'play')
  ready(g)
  assert.equal(g.runner.credits, 20)
  assert.equal(g.runner.core, 0)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(g.handSize('runner'), 8)
})

for (const card of ['the_helpful_ai', 'maxwell_james', 'cybertrooper_talut'])
  test(card + ' and Borrowed Satellite qualify for Clearance and discount Jak', () => {
    const g = deal([card], ['borrowed_satellite', 'globalsec_security_clearance', 'jak_sinclair'])
    ready(g)
    assert.ok(!actions(g).some(a => a.id === 'globalsec_security_clearance' && a.kind === 'play'))
    act(g, 'borrowed_satellite', 'play')
    act(g, 'globalsec_security_clearance', 'play')
    act(g, 'jak_sinclair', 'play')
    assert.equal(g.runner.credits, 14)
    assert.equal(g.handSize('runner'), 6)
  })

test('Access with Guru Davinder cannot pay Obokata’s net damage cost', () => {
  const g = deal(['guru_davinder'], [], { servers: [{ id: 'remote1', root: ['obokata_protocol'] }] })
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  assert.ok(!actions(g).some(a => a.access === 'steal'))
  ready(g)
  assert.equal(g.runner.points, 0)
  assert.equal(g.runner.hand.length, 5)
})

test('Hackerspace discounts each hosted card and grows the grip only with both subtypes', () => {
  const g = deal(['hackerspace'], ['trickster_taka', 'kati_jones'])
  const host = installed(g, 'hackerspace')
  for (const id of ['trickster_taka', 'kati_jones']) {
    const card = act(g, id, 'play')
    move(g, a => a.card === host.uid)
    ready(g)
    assert.equal(card.host, host)
    assert.equal(g.handSize('runner'), id === 'kati_jones' ? 7 : 5)
  }
  assert.equal(g.runner.credits, 19)
})

for (const id of ['dummy_box', 'sacrificial_construct'])
  test(id + ' can save a program from Rototurret, or allow the trash', () => {
    for (const yes of [true, false]) {
      const g = deal([id, 'leech'], ['unity', 'cleaver'], {
        servers: [{ id: 'rd', ice: ['rototurret'] }],
        corp: { readyIce: 'rd' },
      })
      const virus = installed(g, 'leech')
      run(g, 'rd')
      until(g, () => actions(g).some(a => a.card === virus.uid && a.kind === 'select'))
      move(g, a => a.card === virus.uid)
      until(g, () => g.decisionState().choice.choose === 'prevent-rig-trash')
      move(g, a => (yes ? a.card === virus.uid : a.mode === 'decline'))
      if (yes && id === 'dummy_box') move(g, a => a.id === 'unity')
      ready(g)
      assert.equal(virus.zone, yes ? 'installed' : 'discard')
      assert.equal(!!installed(g, id), !(yes && id === 'sacrificial_construct'))
      assert.equal(
        g.runner.discard.some(t => t.id === 'unity'),
        yes && id === 'dummy_box',
      )
      assert.ok(g.runner.hand.some(t => t.id === 'cleaver'))
    }
  })

test('Street Magic can prioritize ending the run or taking damage first', () => {
  for (const stopFirst of [true, false]) {
    const g = deal(['street_magic'], [], { servers: [{ id: 'rd', ice: ['wall_of_thorns'] }], corp: { readyIce: 'rd' } })
    run(g, 'rd')
    until(g, () => g.decisionState().choice.choose === 'firing-order')
    move(g, a => /end the run/i.test(a.label) === stopFirst)
    ready(g)
    assert.equal(g.runner.hand.length, stopFirst ? 5 : 3)
    assert.ok(!g.flags.success)
  }
})

test('Salsette can use Scrubber credits to pay the accessed card’s trash price', () => {
  const g = deal(['salsette_slums', 'scrubber'], [], { ...remote, runner: { credits: 2 } })
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => /Remove from game/.test(a.label))
  assert.equal(g.runner.credits, 0)
  assert.ok(!g.corp.discard.some(t => t.id === 'pad_campaign'))
})

test('Pavilion and Manuel increase the price to trash a resource and Fall Guy can prevent it', () => {
  for (const protect of [true, false]) {
    const g = deal(['wireless_net_pavilion', 'manuel_lattes_de_moura', 'fall_guy'], ['jarogniew_mercs'], {
      corp: { scoredAgenda: 'bellona' },
    })
    const manuel = installed(g, 'manuel_lattes_de_moura')
    act(g, 'jarogniew_mercs', 'play')
    endRunner(g)
    corpReady(g)
    assert.ok(!actions(g).some(a => a.kind === 'trash-resource' && a.id === 'jarogniew_mercs'))
    const bank = g.corp.credits,
      size = g.corp.hand.length
    move(g, a => a.kind === 'trash-resource' && a.card === manuel.uid)
    move(g, a => a.card === g.corp.hand[0].uid)
    until(g, () => g.decisionState().choice.choose === 'prevent-rig-trash')
    move(g, a => (protect ? a.card === manuel.uid : a.mode === 'decline'))
    corpReady(g)
    assert.equal(g.corp.credits, bank - 4)
    assert.equal(g.corp.hand.length, size - 1)
    assert.equal(manuel.zone, protect ? 'installed' : 'discard')
    assert.equal(!!installed(g, 'fall_guy'), !protect)
  }
})

test('Outer ice costs extra to install and rez, and Ice Carver applies during the encounter', () => {
  const g = deal(['network_exchange', 'hernando_cortez', 'xanadu', 'ice_carver', 'cleaver'], [], {
    servers: [{ id: 'rd', ice: ['ice_wall'] }],
    corp: { hand: ['ice_wall'], credits: 15 },
  })
  corpReady(g)
  const wall = g.corp.hand.find(t => t.id === 'ice_wall')!
  move(g, a => a.kind === 'play' && a.card === wall.uid && a.server === 'rd')
  move(g, a => a.mode === 'decline')
  corpReady(g)
  assert.equal(g.corp.credits, 13)
  ready(g)
  const bank = g.corp.credits
  run(g, 'rd')
  rezIce(g)
  until(g, () => g.run?.phase === 'encounter-ice')
  assert.equal(g.corp.credits, bank - 3)
  assert.equal(g.strength(wall), 0)
  ready(g)
  assert.equal(g.strength(wall), 1)
})

test('Order of Sol only refunds the first expenditure to zero each turn', () => {
  const g = deal(['order_of_sol'], ['leech', 'leech'], { runner: { credits: 1 } })
  act(g, 'leech', 'play')
  assert.equal(g.runner.credits, 1)
  act(g, 'leech', 'play')
  assert.equal(g.runner.credits, 0)
})

test('LLDS can fund the first hardware save and sacrifice itself for the second', () => {
  const g = deal(['llds_energy_regulator', 'akamatsu_mem_chip'], [], {
    servers: [{ id: 'rd', ice: ['zed_2_0'] }],
    corp: { readyIce: 'rd' },
  })
  const chip = installed(g, 'akamatsu_mem_chip')
  run(g, 'rd')
  for (const cash of [true, false]) {
    until(g, () => actions(g).some(a => a.card === chip.uid && a.kind === 'select'))
    move(g, a => a.card === chip.uid)
    until(g, () => g.decisionState().choice.choose === 'prevent-rig-trash')
    move(g, a => a.card === chip.uid)
    assert.equal(g.decisionState().choice.choose, 'hardware-protection')
    move(g, a => (cash ? /Pay/.test(a.label) : /Trash/.test(a.label)))
    assert.equal(g.runner.credits, 17)
    assert.equal(!!installed(g, 'llds_energy_regulator'), cash)
  }
  ready(g)
  assert.equal(chip.zone, 'installed')
})

test('The Black File delays a six-point starter Corp victory until the third counter', () => {
  const g = deal(['the_black_file'], [], {
    corp: { scoredAgenda: 'vanity_project' },
    servers: [{ id: 'remote1', root: ['project_atlas'] }],
    rigPower: { the_black_file: 1 },
  })
  corpReady(g)
  for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  ready(g)
  assert.equal(g.corp.points, 6)
  assert.ok(!g.winner)
  endRunner(g)
  until(g, () => !!g.winner)
  assert.equal(g.winner, 'corp')
  assert.ok(!installed(g, 'the_black_file'))
})

test('An HQ run and bad publicity unlock different resource installs', () => {
  const g = deal(['tallie_perrault'], ['investigative_journalism', 'political_operative'], {
    corp: { hand: ['subliminal_messaging'] },
  })
  ready(g)
  const canPlay = (id: string) => actions(g).some(a => a.id === id && a.kind === 'play')
  assert.ok(!canPlay('political_operative') && !canPlay('investigative_journalism'))
  run(g, 'hq')
  act(g, 'political_operative', 'play')
  assert.ok(!canPlay('investigative_journalism'))
  endRunner(g)
  corpReady(g)
  move(g, a => a.kind === 'play' && a.id === 'subliminal_messaging')
  pick(g, 'tallie_perrault/report', 'yes')
  act(g, 'investigative_journalism', 'play')
  assert.ok(installed(g, 'political_operative') && installed(g, 'investigative_journalism'))
})

test('Borrowing Smoke with Fenris refills one breaker credit on the next turn', () => {
  const g = deal(['corroder'], ['dj_fenris'], { servers: [{ id: 'hq', ice: ['ice_wall'] }], corp: { readyIce: 'hq' } })
  const dj = act(g, 'dj_fenris', 'play')
  pick(g, 'dj_fenris/identity', a => /Smoke/.test(a.label))
  assert.ok(!dj.counters.credit)
  endRunner(g)
  ready(g)
  const bank = g.runner.credits
  assert.equal(dj.counters.credit, 1)
  run(g, 'hq')
  until(g, () => g.run?.phase === 'encounter-ice')
  move(g, a => a.id === 'corroder' && /break/i.test(a.label))
  ready(g)
  assert.equal(g.runner.credits, bank)
  assert.equal(dj.counters.credit, 0)
  assert.ok(g.flags.success)
})

test('Spending from hardware during a run charges The Back and The Twinning', () => {
  const g = deal(['the_back', 'the_twinning', 'touchstone'], [], {
    servers: [{ id: 'hq', ice: ['tollbooth'] }],
    corp: { readyIce: 'hq' },
  })
  act(g, 'sure_gamble', 'play')
  run(g, 'hq')
  until(g, () => g.decisionState().choice.choose === 'funding-source')
  move(g, a => a.mode === 1)
  ready(g)
  assert.equal(g.runner.credits, 22)
  assert.equal(installed(g, 'the_back').counters.power, 1)
  assert.equal(installed(g, 'the_twinning').counters.power, 1)
})
