import assert from 'node:assert/strict'
import test from 'node:test'
import { cards } from '../../catalog.ts'
import type { MissionSetup } from '../../types.ts'
import { actions, move, reopen } from './driver.ts'
import {
  deal,
  ready,
  corpReady,
  run,
  endRunner,
  act,
  until,
  pick,
  rezIce,
  installed,
  remote,
  agenda,
} from './resourceBoard.ts'

function board(id: string, setup: MissionSetup = {}, rig: string[] = [], hand: string[] = [], rd = 'hedge_fund') {
  return deal(rig, hand, setup, 'sure_gamble', rd, { [cards[id].side]: id })
}
const ice = (name: string) => ({ servers: [{ id: 'hq', ice: [name] }], corp: { readyIce: 'hq' } })

test('Andromeda opens with nine cards and discards back down to five', () => {
  const g = board('andromeda_dispossessed_ristie')
  ready(g)
  assert.equal(g.runner.hand.length, 9)
  endRunner(g)
  corpReady(g)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(g.runner.discard.length, 4)
})

for (const [id, size, grip] of [
  ['cerebral_imaging_infinite_frontiers', 2, 5],
  ['cybernetics_division_humanity_upgraded', 4, 4],
  ['nbn_the_world_is_yours', 6, 5],
] as const)
  test(id + ' affects the number of cards retained through both discard phases', () => {
    const g = board(id, { corp: { credits: 2 } })
    corpReady(g)
    for (let i = 0; i < 3; i++) move(g, a => a.kind === 'draw')
    ready(g)
    assert.equal(g.corp.hand.length, size)
    endRunner(g)
    corpReady(g)
    assert.equal(g.runner.hand.length, grip)
  })

test('Az discounts the first eligible install, skipping programs and resetting each turn', () => {
  const g = board('az_mccaffrey_mechanical_prodigy', {}, [], ['leech', 'film_critic', 'cyberfeeder', 'side_hustle'])
  act(g, 'leech', 'play')
  act(g, 'film_critic', 'play')
  assert.equal(g.runner.credits, 19)
  act(g, 'cyberfeeder', 'play')
  assert.equal(g.runner.credits, 17)
  endRunner(g)
  act(g, 'side_hustle', 'play')
  assert.equal(g.runner.credits, 17)
})

test('Earth Station taxes HQ on the front and remotes on the back', () => {
  for (const flip of [false, true]) {
    const g = board('earth_station_sea_headquarters', { ...remote, corp: { hand: ['pad_campaign'] } })
    corpReady(g)
    if (flip) move(g, a => a.kind === 'ability' && a.card === g.corp.identity.uid)
    assert.ok(!actions(g).some(a => a.kind === 'play' && a.server === 'new'))
    run(g, flip ? 'remote1' : 'hq')
    ready(g)
    assert.equal(g.runner.credits, flip ? 14 : 19)
  }
})

test('Replicating Perfection unlocks a remote after even a failed central run', () => {
  const g = board('jinteki_replicating_perfection', {
    ...ice('ice_wall'),
    servers: [...ice('ice_wall').servers, ...agenda.servers],
  })
  ready(g)
  assert.ok(!actions(g).some(a => a.kind === 'run' && a.server === 'remote1'))
  run(g, 'hq')
  ready(g)
  assert.ok(!g.flags.success)
  run(g, 'remote1')
  ready(g)
  assert.equal(g.runner.points, 2)
})

test('Haarpsichord blocks a second steal until the next turn', () => {
  const g = board('haarpsichord_studios_entertainment_unleashed', {}, [], [], 'project_atlas')
  run(g, 'rd')
  run(g, 'rd')
  ready(g)
  assert.equal(g.runner.points, 2)
  endRunner(g)
  run(g, 'rd')
  ready(g)
  assert.equal(g.runner.points, 4)
})

test('Harishchandra reveals the grip only while the Runner is tagged', () => {
  const g = board('harishchandra_ent_where_youre_the_star', {}, [], ['jarogniew_mercs', 'cleaver'])
  ready(g)
  const check = (visible: boolean) => {
    for (const game of [g, reopen(g)]) {
      const hand = game.project('corp').runner.hand
      assert.ok(hand.length)
      assert.ok(hand.every(p => !!p.id === visible))
      assert.equal(
        hand.some(p => p.id === 'cleaver'),
        visible,
      )
      assert.ok(game.project('runner').runner.hand.some(p => p.id === 'cleaver'))
    }
  }
  check(false)
  act(g, 'jarogniew_mercs', 'play')
  ready(g)
  check(true)
  move(g, a => /Remove.*tag/i.test(a.label))
  check(false)
})

test('SYNC raises the basic tag removal price and flips to offer a free resource trash', () => {
  const g = board('sync_everything_everywhere', {}, ['rogue_trading'], ['jarogniew_mercs', 'jarogniew_mercs'])
  act(g, 'jarogniew_mercs', 'play')
  move(g, a => /Remove.*tag/i.test(a.label))
  assert.equal(g.runner.credits, 17)
  act(g, 'jarogniew_mercs', 'play')
  endRunner(g)
  corpReady(g)
  const bank = g.corp.credits
  move(g, a => a.kind === 'ability' && a.card === g.corp.identity.uid)
  move(g, a => a.kind === 'trash-resource' && a.id === 'rogue_trading')
  assert.equal(g.corp.credits, bank)
  assert.ok(!installed(g, 'rogue_trading'))
})

test('ACME counts the Runner as tagged at outer ice without placing a lasting tag', () => {
  const g = board('acme_consulting_the_truth_you_need', ice('ice_wall'), ['rachel_beckman'])
  run(g, 'hq')
  ready(g)
  assert.equal(g.runner.tags, 0)
  assert.ok(!installed(g, 'rachel_beckman'))
})

test('Gagarin can charge for access to an agenda before it is revealed', () => {
  for (const pay of [true, false]) {
    const g = board('gagarin_deep_space_expanding_the_horizon', agenda)
    run(g, 'remote1')
    until(g, () => g.decisionState().choice.choose === 'access-fee')
    assert.ok(!actions(g).some(a => /Offworld/i.test(a.label)))
    move(g, a => a.answer === pay)
    ready(g)
    assert.equal(g.runner.credits, pay ? 19 : 20)
    assert.equal(g.runner.points, pay ? 2 : 0)
  }
})

test('Chronos can choose or decline to choose the first net damage card', () => {
  for (const inspect of [true, false]) {
    const g = board('chronos_protocol_selective_mind_mapping', ice('wall_of_thorns'), [], ['cleaver'])
    const t = g.runner.hand.find(p => p.id === 'cleaver')!
    run(g, 'hq')
    until(g, () => g.decisionState().choice.choose === 'inspect-net-damage')
    assert.ok(!g.project('corp').runner.hand.some(p => p.id === t.id))
    move(g, a => a.answer === inspect)
    if (inspect) {
      move(g, a => a.card === t.uid)
      assert.equal(t.zone, 'discard')
    }
    ready(g)
    assert.equal(g.runner.hand.length, 3)
    run(g, 'hq')
    ready(g)
    assert.equal(g.runner.hand.length, 1)
  }
})

test('Skorpios can decline on one batch before removing a card from a later batch', () => {
  const g = board('skorpios_defense_systems_persuasive_power', ice('wall_of_thorns'))
  for (const remove of [false, true]) {
    run(g, 'hq')
    until(g, () => g.decisionState().choice.choose === 'replace-heap-trash')
    const choices = actions(g).filter(a => a.kind === 'select')
    assert.equal(choices.length, 2)
    move(g, remove ? choices[1] : a => a.mode === 'decline')
    ready(g)
    assert.equal(g.runner.discard.length, remove ? 3 : 2)
    assert.ok(g.runner.discard.some(p => p.uid === choices[0].card))
    assert.equal(
      g.runner.discard.some(p => p.uid === choices[1].card),
      !remove,
    )
  }
})

test('Smoke spends her breaker credit once for the first wall', () => {
  const g = board('ele_smoke_scovak_cynosure_of_the_net', ice('ice_wall'), ['corroder'])
  for (let i = 0; i < 2; i++) {
    run(g, 'hq')
    until(g, () => g.run?.phase === 'encounter-ice')
    move(g, a => a.id === 'corroder' && /break/i.test(a.label))
    ready(g)
    assert.equal(g.runner.credits, 20 - i)
    assert.ok(!g.runner.identity.counters.credit)
  }
})

test('Whizzard offsets three of the four credits to trash PAD Campaign', () => {
  const g = board('whizzard_master_gamer', remote)
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => a.access === 'trash')
  ready(g)
  assert.equal(g.runner.credits, 19)
  assert.equal(g.runner.identity.counters.credit, 0)
  assert.ok(g.corp.discard.some(t => t.id === 'pad_campaign'))
})

test('Weyland can advance ice with a recurring credit that cannot advance an agenda', () => {
  const g = board('weyland_consortium_because_we_built_it', {
    servers: [...ice('ice_wall').servers, ...agenda.servers],
  })
  corpReady(g)
  move(g, a => a.kind === 'advance' && a.id === 'offworld_office')
  assert.equal(g.corp.credits, 4)
  move(g, a => a.kind === 'advance' && a.id === 'ice_wall')
  assert.equal(g.corp.credits, 4)
  assert.equal(g.corp.identity.counters.credit, 0)
})

test('Making News pays two of its Hunter trace boost from the identity', () => {
  const g = board('nbn_making_news', ice('hunter'))
  ready(g)
  const bank = g.corp.credits
  run(g, 'hq')
  until(g, () => g.decisionState().choice.choose === 'bid')
  move(g, a => a.mode === 3)
  move(g, a => a.mode === 0)
  ready(g)
  assert.equal(g.corp.credits, bank - 1)
  assert.equal(g.runner.tags, 1)
})

test('Nisei Division refunds one after the Snowflake bids are revealed', () => {
  const g = board('nisei_division_the_next_generation', ice('snowflake'))
  ready(g)
  const bank = g.corp.credits
  run(g, 'hq')
  until(g, () => g.decisionState().choice.choose === 'bid')
  move(g, a => a.mode === 2)
  move(g, a => a.mode === 0)
  ready(g)
  assert.equal(g.corp.credits, bank - 1)
  assert.ok(!g.flags.success)
})

test('GameNET earns one credit when Tollbooth takes three from the Runner', () => {
  const g = board('gamenet_where_dreams_are_real', ice('tollbooth'))
  ready(g)
  const bank = g.corp.credits
  run(g, 'hq')
  ready(g)
  assert.equal(g.corp.credits, bank + 1)
  assert.equal(g.runner.credits, 17)
})

test('Industrial Genomics raises the trash price per facedown card', () => {
  const g = board('industrial_genomics_growing_solutions', remote)
  corpReady(g)
  move(g, a => a.kind === 'draw')
  run(g, 'remote1')
  assert.equal(g.corp.discard.length, 2)
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => a.access === 'trash')
  ready(g)
  assert.equal(g.runner.credits, 14)
})

test('Kit’s first encounter turns a barrier into a legal decoder target', () => {
  const g = board('rielle_kit_peddler_transhuman', ice('ice_wall'), ['gordian_blade'])
  const breakWithDecoder = (a: { id?: string; label: string }) => a.id === 'gordian_blade' && /break/i.test(a.label)
  run(g, 'hq')
  until(g, () => g.run?.phase === 'encounter-ice')
  move(g, breakWithDecoder)
  ready(g)
  assert.ok(g.flags.success)
  run(g, 'hq')
  until(g, () => g.run?.phase === 'encounter-ice')
  assert.ok(!actions(g).some(breakWithDecoder))
  ready(g)
  assert.equal(g.flags.success, 1)
})

test('Stronger Together boosts a bioroid during the encounter', () => {
  const g = board('haas_bioroid_stronger_together', ice('viktor_1_0'), ['gordian_blade'])
  run(g, 'hq')
  until(g, () => g.run?.phase === 'encounter-ice')
  const target = g.run!.ice!
  assert.equal(g.strength(target), target.card.strength! + 1)
})

test('Reina only increases the first ice rez cost', () => {
  const g = board('reina_roja_freedom_fighter', { servers: ['hq', 'rd'].map(id => ({ id, ice: ['ice_wall'] })) })
  ready(g)
  const bank = g.corp.credits
  for (const server of ['hq', 'rd']) {
    run(g, server)
    rezIce(g)
    ready(g)
    assert.equal(g.corp.credits, bank - (server === 'hq' ? 2 : 3))
  }
})

test('Jesminder must end the run if the Funhouse tag cost would be prevented', () => {
  const g = board('jesminder_sareen_girl_behind_the_curtain', ice('funhouse'))
  run(g, 'hq')
  ready(g)
  assert.equal(g.runner.tags, 0)
  assert.ok(!g.flags.success)
})

test('Hoshiko’s digital reverse gives DreamNet its additional payout', () => {
  const g = board('hoshiko_shiro_untold_protagonist', {}, ['dreamnet'])
  run(g, 'rd')
  ready(g)
  assert.equal(g.runner.credits, 20)
  endRunner(g)
  ready(g)
  assert.equal(g.runner.credits, 24)
  run(g, 'rd')
  ready(g)
  assert.equal(g.runner.credits, 25)
})

test('Sunny meets the Underworld Contact link threshold without other cards', () => {
  const g = board('sunny_lebeau_security_specialist', {}, ['underworld_contact'])
  ready(g)
  assert.equal(g.runner.credits, 21)
})

for (const id of ['harmony_medtech_biomedical_pioneer', 'issuaq_adaptics_sustaining_diversity'])
  test(id + ' can reach the Corp’s reduced goal of five in starter', () => {
    const g = board(id, { corp: { scoredAgenda: 'bellona' }, servers: [{ id: 'remote1', root: ['project_atlas'] }] })
    corpReady(g)
    for (let i = 0; i < 3; i++) move(g, a => a.kind === 'advance')
    if (id.startsWith('issuaq')) {
      endRunner(g)
      corpReady(g)
    }
    move(g, a => a.kind === 'score')
    assert.equal(g.corp.points, 5)
    until(g, () => !!g.winner)
    assert.equal(g.winner, 'corp')
  })

test('Chaos Theory has room for a fifth memory unit without trashing a program', () => {
  const g = board('chaos_theory_wunderkind', {}, ['magnum_opus', 'gordian_blade', 'corroder'], ['leech'])
  act(g, 'leech', 'play')
  ready(g)
  assert.equal(g.rig.length, 4)
  assert.equal(g.runner.discard.length, 0)
})

test('A double trash with Light the Fire gives CTM only one opportunity to trace', () => {
  const id = 'nbn_controlling_the_message'
  const g = board(id, { servers: [{ id: 'remote1', root: ['pad_campaign', 'anoetic_void'] }] }, ['light_the_fire'])
  act(g, 'light_the_fire')
  pick(g, id + '/trace', 'yes')
  move(g, a => a.mode === 0)
  move(g, a => a.mode === 0)
  ready(g)
  assert.equal(g.runner.tags, 1)
  assert.ok(g.corp.discard.some(t => t.id === 'pad_campaign'))
  assert.ok(g.corp.discard.some(t => t.id === 'anoetic_void'))
})

test('Only the first of two Hyoubu reveals earns a credit', () => {
  const id = 'hyoubu_institute_absolute_clarity',
    g = board(id)
  corpReady(g)
  for (const pile of ['stack', 'grip']) {
    move(g, a => a.kind === 'ability' && a.id === id)
    pick(g, id + '/grip-or-stack-to-reveal', pile)
    assert.equal(g.corp.credits, 6)
  }
})
