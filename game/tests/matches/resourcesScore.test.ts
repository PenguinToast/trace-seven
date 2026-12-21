import assert from 'node:assert/strict'
import test from 'node:test'
import { move, actions, ruleAt } from './driver.ts'
import {
  deal,
  until,
  ready,
  installed,
  act,
  pick,
  run,
  optional,
  targets,
  endRunner,
  remote,
  agenda,
  corpReady,
  twoRemotes,
  pads,
} from './resourceBoard.ts'

test('Cacophony spends two steal counters to sabotage three after the final action', () => {
  for (const answer of optional) {
    const g = deal(['cacophony'], [], { ...agenda, rigPower: { cacophony: 1 } })
    run(g, 'remote1')
    ready(g)
    const size = g.corp.discard.length
    endRunner(g)
    pick(g, 'cacophony/spend-power-to-sabotage', answer)
    assert.equal(installed(g, 'cacophony').counters.power || 0, answer === 'yes' ? 0 : 2)
    if (answer === 'yes') move(g, a => /R&D/.test(a.label))
    assert.equal(g.corp.discard.length, size + (answer === 'yes' ? 3 : 0))
  }
})

for (const id of ['data_dealer', 'artist_colony', 'the_shadow_net', 'liberated_chela'])
  test(id + ' forfeits the chosen stolen agenda to fund its ability', () => {
    const chela = id === 'liberated_chela'
    for (const answer of chela || id === 'artist_colony' ? targets : ['#target']) {
      const g = deal(
        chela ? [id, 'joshua_b'] : [id],
        [],
        {
          ...agenda,
          corp: { scoredAgenda: 'project_atlas' },
          runner: { discard: ['sure_gamble', 'easy_mark'] },
        },
        'cleaver',
        'project_vitruvius',
      )
      if (chela) pick(g, 'joshua_b/gain-click', 'no')
      run(g, 'rd')
      run(g, 'remote1')
      ready(g)
      if (chela) {
        endRunner(g)
        pick(g, 'joshua_b/gain-click', 'yes')
      }
      const resource = act(g, id)
      pick(g, id + '/forfeit', a => /Offworld Office/.test(a.label))
      if (chela) {
        pick(g, id + '/cancel', answer)
        assert.equal(g.corp.points, answer === 'decline' ? 2 : 0)
        assert.equal(resource.zone === 'scored', answer === 'decline')
      }
      if (id === 'artist_colony') {
        pick(g, id + '/install-card', answer)
        assert.equal(!!installed(g, 'cleaver'), answer === '#target')
      }
      if (id === 'the_shadow_net') pick(g, id + '/event', a => /Sure Gamble/.test(a.label))
      if (id === 'data_dealer' || id === 'the_shadow_net') assert.equal(g.runner.credits, 29)
      assert.equal(g.runner.points, chela && answer === 'decline' ? 4 : 2)
      assert.ok(g.runner.scored.some(t => t.id === 'project_vitruvius'))
      assert.ok(!g.runner.scored.some(t => t.id === 'offworld_office'))
    }
  })

for (const [id, op, question] of [
  ['lago_paranoa_shelter', 'pad_campaign', 'trash-top-of-stack-to-draw'],
  ['pad_tap', 'hedge_fund', 'optional-reward'],
  ['tallie_perrault', 'subliminal_messaging', 'report'],
])
  test(id + ' responds to a Corp click during their turn', () => {
    for (const answer of optional) {
      const g = deal([id], [], { corp: { hand: [op] } })
      corpReady(g)
      const top = g.runner.deck[0]
      move(g, a => a.kind === 'play' && a.id === op)
      pick(g, id + '/' + question, answer)
      const yes = answer === 'yes'
      if (id === 'pad_tap') assert.equal(g.runner.credits, yes ? 21 : 20)
      if (id === 'tallie_perrault') {
        assert.equal(g.corp.badPub, Number(yes))
        assert.equal(g.runner.tags, Number(yes))
      }
      if (id === 'lago_paranoa_shelter') {
        assert.equal(top.zone, yes ? 'discard' : 'deck')
        assert.equal(g.runner.hand.length, yes ? 6 : 5)
      }
    }
  })

test('Vipaka can return from the heap as the Corp scores Project Atlas', () => {
  for (const answer of optional) {
    const g = deal([], [], {
      runner: { discard: ['reboot_vipaka'] },
      servers: [{ id: 'remote1', root: ['project_atlas'] }],
    })
    corpReady(g)
    for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
    move(g, a => a.kind === 'score')
    pick(g, 'reboot_vipaka/install', answer)
    assert.equal(g.corp.points, 2)
    assert.equal(!!installed(g, 'reboot_vipaka'), answer === 'yes')
  }
})

test('Councilman can pay the rez cost to lock a PAD Campaign for the turn', () => {
  for (const answer of optional) {
    const g = deal(['councilman'], [], remote)
    corpReady(g)
    const pad = pads(g)[0]
    move(g, a => a.kind === 'rez' && a.card === pad.uid)
    pick(g, 'councilman/derez', answer)
    assert.equal(!!pad.rezzed, answer === 'no')
    assert.equal(g.runner.credits, answer === 'yes' ? 18 : 20)
    assert.ok(!actions(g).some(a => a.kind === 'rez' && a.card === pad.uid))
  }
})

test('Raymond Flint exposes exactly the selected facedown root', () => {
  const g = deal(['raymond_flint'], [], twoRemotes)
  const [a, b] = pads(g)
  act(g, 'raymond_flint')
  pick(g, 'raymond_flint/expose', x => x.card === b.uid)
  assert.ok(g.flags['exposedBy:' + b.uid])
  assert.ok(!g.flags['exposedBy:' + a.uid])
})

test('Political Operative trashes only the selected PAD for its printed cost', () => {
  const g = deal(['political_operative'], [], twoRemotes)
  const [a, b] = pads(g)
  corpReady(g)
  for (const p of [a, b]) move(g, x => x.kind === 'rez' && x.card === p.uid)
  act(g, 'political_operative')
  pick(g, 'political_operative/target', x => x.card === b.uid)
  assert.equal(a.zone, 'installed')
  assert.equal(b.zone, 'discard')
  assert.equal(g.runner.credits, 16)
})

test('Muertos forces a derez and offers a free rez if it trashes to draw', () => {
  for (const answer of targets) {
    const id = 'muertos_gang_member'
    const g = deal([], [id], twoRemotes)
    const [a, b] = pads(g)
    corpReady(g)
    for (const p of [a, b]) move(g, x => x.kind === 'rez' && x.card === p.uid)
    act(g, id, 'play')
    pick(g, id + '/derez', x => x.card === b.uid)
    assert.ok(a.rezzed && !b.rezzed)
    const corpCredits = g.corp.credits
    act(g, id)
    pick(g, id + '/rez', answer)
    ready(g)
    assert.equal(!!b.rezzed, answer === '#target')
    assert.equal(g.corp.credits, corpCredits)
    assert.equal(g.runner.hand.length, 5)
  }
})

test('Film Critic can host an agenda and then add it to the score area without stealing', () => {
  for (const answer of optional) {
    const g = deal(['film_critic'], [], agenda)
    run(g, 'remote1')
    pick(g, 'film_critic/host-agenda', answer)
    ready(g)
    assert.equal(g.runner.points, answer === 'yes' ? 0 : 2)
    if (answer === 'yes') act(g, 'film_critic')
    assert.equal(g.runner.points, 2)
    assert.equal(!!g.flags.steal, answer === 'no')
    assert.equal(g.runner.clicks, answer === 'yes' ? 1 : 3)
  }
})

test('Daeg can charge a power resource after both scoring and stealing', () => {
  const g = deal(
    ['daeg_first_net_cat', 'angel_arena'],
    [],
    { servers: [{ id: 'remote1', root: ['project_atlas'] }], rigPower: { angel_arena: 2 } },
    'sure_gamble',
    'project_atlas',
  )
  corpReady(g)
  for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  const arena = installed(g, 'angel_arena')
  move(g, a => a.card === arena.uid)
  ready(g)
  assert.equal(arena.counters.power, 3)
  run(g, 'rd')
  until(g, () => actions(g).some(a => a.card === arena.uid) && !g.run?.ice && g.runner.points === 2)
  move(g, a => a.card === arena.uid)
  assert.equal(arena.counters.power, 4)
})

test('Kasi String converts into an agenda when charged externally', () => {
  const g = deal(['kasi_string', 'stoneship_chart_room', 'jackpot'], [], { rigPower: { kasi_string: 3 } })
  pick(g, 'jackpot/store', 'yes')
  act(g, 'stoneship_chart_room', 'ability', /charge/i)
  if (ruleAt(g) !== 'jackpot/claim') move(g, a => a.card === installed(g, 'kasi_string').uid)
  pick(g, 'jackpot/claim', '#positive')
  assert.equal(g.runner.points, 1)
  assert.equal(g.runner.credits, 21)
})

test('An older scored agenda trips The Source, Word on the Street and Fan Site', () => {
  const g = deal(['word_on_the_street', 'the_source', 'fan_site', 'spoilers', 'human_first', 'aaron_marron'], [], {
    servers: [{ id: 'remote1', root: ['hostile_takeover'] }],
  })
  corpReady(g)
  const top = g.corp.deck[0]
  for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  ready(g)
  assert.equal(g.corp.points, 1)
  assert.equal(g.runner.points, 0)
  assert.equal(g.runner.scored[0].id, 'fan_site')
  assert.equal(g.runner.credits, 25)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(top.zone, 'discard')
  assert.equal(installed(g, 'aaron_marron').counters.power, 2)
  assert.ok(!installed(g, 'the_source') && !installed(g, 'word_on_the_street'))
})

test('Scoring a new agenda must also score Word on the Street for minus one', () => {
  const g = deal(['word_on_the_street'], [], { corp: { hand: ['hostile_takeover'] } })
  corpReady(g)
  move(g, a => a.kind === 'play' && a.id === 'hostile_takeover')
  for (let i = 0; i < 2; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  ready(g)
  assert.equal(g.corp.points, 0)
  assert.equal(g.corp.scored.length, 2)
})

test('The Archivist traces a scored initiative and Power Tap pays even on failure', () => {
  const g = deal(['the_archivist', 'power_tap'], [], { servers: [{ id: 'remote1', root: ['clone_retirement'] }] })
  corpReady(g)
  for (let i = 0; i < 2; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  until(g, () => g.decisionState().choice.choose === 'bid')
  move(g, a => a.mode === 0)
  move(g, a => a.mode === 0)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.runner.credits, 21)
})

test('A Gang Sign steal clears City Hall and funds Aaron', () => {
  const g = deal(
    ['gang_sign', 'aaron_marron', 'new_angeles_city_hall'],
    ['jarogniew_mercs'],
    {
      servers: [{ id: 'remote1', root: ['project_atlas'] }],
    },
    'sure_gamble',
    'offworld_office',
  )
  corpReady(g)
  for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
  move(g, a => a.kind === 'score')
  ready(g)
  assert.equal(g.runner.points, 2)
  assert.ok(!installed(g, 'new_angeles_city_hall'))
  act(g, 'jarogniew_mercs', 'play')
  act(g, 'aaron_marron')
  assert.equal(installed(g, 'aaron_marron').counters.power, 3)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.hand.length, 5)
})

test('Paying the steal surcharge trashes The Source', () => {
  const g = deal(['the_source'], [], agenda)
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => a.access === 'steal')
  ready(g)
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.credits, 17)
  assert.ok(!installed(g, 'the_source'))
})

test('Corporate Defector reveals a basic draw to the Runner, Find the Truth reveals Stoneship draws to the Corp', () => {
  const g = deal(['corporate_defector', 'find_the_truth', 'stoneship_chart_room'])
  corpReady(g)
  move(g, a => a.kind === 'draw')
  assert.match(g.project('runner').log.join(' '), /reveal.*Hedge Fund/i)
  act(g, 'stoneship_chart_room', 'ability', /draw/i)
  ready(g)
  assert.equal(g.runner.hand.length, 7)
  assert.match(g.project('corp').log.join(' '), /reveal.*Sure Gamble/i)
})

test('The Corp can spend a click and 3 credits to trash PAD Tap', () => {
  const g = deal(['pad_tap'])
  corpReady(g)
  move(g, a => a.card === installed(g, 'pad_tap').uid)
  assert.equal(g.corp.credits, 2)
  assert.equal(g.corp.clicks, 2)
  assert.equal(g.rig.length, 0)
})

test('Hatchet Job uninstalls a Gang Member without trashing it', () => {
  const g = deal(['muertos_gang_member'], [], { ...remote, corp: { hand: ['hatchet_job'] } })
  const member = installed(g, 'muertos_gang_member')
  corpReady(g)
  move(g, a => a.kind === 'play' && a.id === 'hatchet_job')
  move(g, a => a.mode === 0)
  move(g, a => a.mode === 0)
  pick(g, 'muertos_gang_member/rez', '#target')
  assert.equal(member.zone, 'hand')
  assert.ok(pads(g)[0].rezzed)
})

test('Journalism gives Raymond a breach and Tallie a draw', () => {
  const g = deal(
    ['investigative_journalism', 'raymond_flint', 'tallie_perrault', 'human_first'],
    [],
    {},
    'sure_gamble',
    'project_atlas',
  )
  act(g, 'investigative_journalism')
  ready(g)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.credits, 22)
  act(g, 'tallie_perrault')
  assert.equal(g.runner.hand.length, 6)
})
