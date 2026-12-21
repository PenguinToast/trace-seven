import assert from 'node:assert/strict'
import test from 'node:test'
import { move, actions } from './driver.ts'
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
  paid,
  centrals,
  walls,
  pads,
} from './resourceBoard.ts'

for (const id of ['security_testing', 'patron', 'temujin_contract'])
  test(id + ' pays only for the chosen run', () => {
    const contract = id === 'temujin_contract'
    for (const server of ['archives', 'hq', 'rd', contract ? 'remote1' : 'skip']) {
      const g = contract ? deal([], [id], { servers: [{ id: 'remote1', root: ['pad_campaign'] }] }) : deal([id])
      if (contract) act(g, id, 'play')
      pick(g, id + '/server', server)
      run(g, server === 'skip' ? 'archives' : server)
      ready(g)
      if (contract) assert.equal(installed(g, id).counters.credit, 16)
      assert.equal(g.runner.credits, id === 'security_testing' && server !== 'skip' ? 22 : 20)
      assert.equal(g.runner.hand.length, contract ? 4 : id === 'patron' && server !== 'skip' ? 7 : 5)
    }
  })

for (const id of ['motivation', 'globalsec_security_clearance', 'find_the_truth'])
  test(id + ' offers private information only on acceptance', () => {
    for (const answer of optional) {
      const g = deal([id, 'access_to_globalsec', 'access_to_globalsec'])
      if (id === 'find_the_truth') run(g, 'archives')
      pick(g, id + (id === 'motivation' ? '/look-at-stack' : '/look'), answer)
      ready(g)
      for (const seat of ['runner', 'corp'] as const)
        assert.equal(
          g.project(seat).log.some(s => /Top of (R&D|stack)/i.test(s)),
          seat === 'runner' && answer === 'yes',
        )
    }
  })

for (const [id, server] of [
  ['eden_shard', 'rd'],
  ['utopia_shard', 'hq'],
  ['hades_shard', 'archives'],
])
  test(id + ' can replace the breach with a free install', () => {
    for (const answer of optional) {
      const g = deal([], [id])
      run(g, server)
      pick(g, id + '/install-shard', answer)
      ready(g)
      assert.equal(!!installed(g, id), answer === 'yes')
      assert.equal(g.runner.credits, 20)
    }
  })

for (const [id, question] of [
  ['aeneas_informant', 'reveal'],
  ['psych_mike', 'optional-reward'],
  ['kasi_string', 'power'],
])
  test(id + ' can collect or decline a run reward', () => {
    for (const answer of optional) {
      const g = deal([id], [], { ...remote, rigPower: { kasi_string: 3 } })
      run(g, id === 'psych_mike' ? 'rd' : 'remote1')
      pick(g, id + '/' + question, answer)
      ready(g)
      if (id === 'kasi_string') assert.equal(g.runner.points, Number(answer === 'yes'))
      else assert.equal(g.runner.credits, answer === 'yes' ? 21 : 20)
    }
  })

test('Bank Job pays instead of breaching, even if the Runner takes zero', () => {
  for (const answer of ['#positive', '#zero', 'breach']) {
    const g = deal([], ['bank_job'], agenda)
    act(g, 'bank_job', 'play')
    run(g, 'remote1')
    pick(g, 'bank_job/payout', answer)
    ready(g)
    assert.equal(g.runner.credits > 19, answer === '#positive')
    assert.equal(g.runner.points, answer === 'breach' ? 2 : 0)
  }
})

test('Jackpot! distinguishes declining from taking zero on a steal', () => {
  for (const answer of ['#zero', '#positive', 'decline']) {
    const g = deal(['jackpot'], [], agenda)
    pick(g, 'jackpot/store', 'yes')
    run(g, 'remote1')
    pick(g, 'jackpot/claim', answer)
    ready(g)
    assert.equal(g.runner.credits, answer === '#positive' ? 21 : 20)
    assert.equal(g.rig.length, Number(answer === 'decline'))
  }
})

test('Crypt can spend the counters from three successful Archives runs', () => {
  for (const answer of ['no', ...targets]) {
    const g = deal(['crypt'], [], {}, 'leech')
    for (let i = 0; i < (answer === 'no' ? 1 : 3); i++) {
      run(g, 'archives')
      pick(g, 'crypt/optional-reward', answer === 'no' ? 'no' : 'yes')
      assert.equal(installed(g, 'crypt').counters.virus || 0, answer === 'no' ? 0 : i + 1)
    }
    ready(g)
    if (answer !== 'no') {
      act(g, 'crypt')
      pick(g, 'crypt/install-card', answer)
      assert.equal(!!installed(g, 'leech'), answer === '#target')
      assert.ok(!installed(g, 'crypt'))
    }
  }
})

test('Crowdfunding can come back from the heap after three successes', () => {
  for (const answer of optional) {
    const g = deal([], [], { runner: { discard: ['crowdfunding'] } })
    for (let i = 0; i < 3; i++) run(g, 'archives')
    endRunner(g)
    pick(g, 'crowdfunding/recur', answer)
    assert.equal(installed(g, 'crowdfunding')?.counters.credit ?? 0, answer === 'yes' ? 3 : 0)
  }
})

test('Knickknack sells installed cards on run initiation, triggering District 99', () => {
  for (const answer of ['yes', 'no', 'decline']) {
    const g = deal(['knickknack_obrian', 'cleaver', 'district_99'])
    run(g, 'archives')
    pick(
      g,
      'knickknack_obrian/trash-for-credits-and-draw',
      answer === 'decline' ? answer : a => /Cleaver/.test(a.label),
    )
    assert.equal(g.rig.length, answer === 'decline' ? 3 : 2)
    if (answer !== 'decline') pick(g, 'district_99/optional-reward', answer)
    ready(g)
    assert.equal(g.runner.credits, answer === 'decline' ? 20 : 23)
    assert.equal(g.runner.hand.length, answer === 'decline' ? 5 : 6)
    assert.equal(installed(g, 'district_99').counters.power || 0, Number(answer === 'yes'))
  }
})

test('Twinning and Pretty Mary add accesses to the same breach in sequence', () => {
  for (const answer of ['none', ...optional]) {
    const g = deal(
      ['the_twinning', 'pretty_mary_da_silva'],
      [],
      { rigPower: { the_twinning: 1 } },
      'sure_gamble',
      'project_vitruvius',
    )
    run(g, 'rd')
    pick(g, 'the_twinning/power-counters-for-extra-access', answer === 'none' ? '#zero' : '#positive')
    assert.equal(installed(g, 'the_twinning').counters.power || 0, Number(answer === 'none'))
    if (answer !== 'none') pick(g, 'pretty_mary_da_silva/extra-rd-access', answer)
    until(g, () => !!g.winner || g.decisionState().choice.choose === 'action')
    assert.equal(g.runner.points, answer === 'none' ? 2 : answer === 'no' ? 4 : 6)
  }
})

test('Whistleblower names the agenda before seeing it and avoids its steal cost', () => {
  for (const answer of optional) {
    const g = deal(['whistleblower'], [], { servers: [{ id: 'remote1', root: ['bellona'] }] })
    run(g, 'remote1')
    pick(g, 'whistleblower/trash-to-name-agenda', answer)
    assert.equal(g.decisionState().choice.choose === 'agenda-to-steal-for-free', answer === 'yes')
    if (answer === 'yes') pick(g, 'whistleblower/agenda-to-steal-for-free', a => a.label === 'Bellona')
    ready(g)
    assert.equal(g.runner.points, answer === 'yes' ? 3 : 0)
    assert.equal(g.runner.credits, 20)
  }
})

test('Jak Sinclair can start a clickless run before the action phase', () => {
  for (const answer of optional) {
    const g = deal(['jak_sinclair'], [], agenda)
    pick(g, 'jak_sinclair/run', answer)
    assert.equal(g.decisionState().choice.choose, answer === 'yes' ? 'run-server' : 'action')
    if (answer === 'yes') pick(g, 'jak_sinclair/run-server', a => /Server 1/i.test(a.label))
    ready(g)
    assert.equal(g.runner.points, answer === 'yes' ? 2 : 0)
    assert.equal(g.runner.clicks, 4)
  }
})

for (const id of ['light_the_fire', 'hannah_wheels_pilintra', 'debbie_downtown_moreira'])
  test(id + ' attacks the selected remote', () => {
    const g = deal([id], [], { servers: [...agenda.servers, { id: 'remote2', root: ['pad_campaign'] }] })
    act(g, id)
    pick(g, id + (id === 'light_the_fire' ? '/remote-to-run' : '/run-server'), a => /Server 1/i.test(a.label))
    ready(g)
    assert.equal(g.runner.points, id === 'light_the_fire' ? 0 : 2)
    if (id === 'light_the_fire') assert.equal(g.runner.core, 1)
    assert.equal(g.runner.clicks, id === 'hannah_wheels_pilintra' ? 4 : 3)
  })

test('Showdown presents both servers and the Corp can decline to give up ice', () => {
  for (const server of ['rd', 'archives'])
    for (const answer of targets) {
      const g = deal(
        ['climactic_showdown'],
        [],
        { servers: ['rd', 'archives'].map(id => ({ id, ice: ['ice_wall'] })) },
        'sure_gamble',
        'offworld_office',
      )
      pick(g, 'climactic_showdown/server-to-challenge', server)
      pick(g, 'climactic_showdown/protecting-ice-to-trash', answer)
      run(g, 'hq')
      until(g, () => !!g.winner || g.decisionState().choice.choose === 'action')
      assert.equal(g.servers.find(s => s.id === server)!.ice.length, Number(answer === 'decline'))
      assert.equal(g.runner.points, answer === 'decline' ? 6 : 2)
    }
})

test('Calling Card returns three turns later to the named server', () => {
  for (const server of ['rd', 'hq', 'archives']) {
    const g = deal([], ['reboot_calling_card'])
    act(g, 'reboot_calling_card', 'play')
    pick(g, 'reboot_calling_card/server', server)
    for (let i = 0; i < 3; i++) endRunner(g)
    ready(g)
    assert.ok(g.flags['success:' + server])
    assert.equal(g.runner.credits, 36)
    assert.equal(g.rig.length, 0)
  }
})

test('Human Rights Riot follows a named Neutralizing Agent trash with a loss from HQ', () => {
  const g = deal(['reboot_human_rights_riot'], ['reboot_neutralizing_agent'])
  const agent = act(g, 'reboot_neutralizing_agent', 'play')
  pick(g, 'reboot_neutralizing_agent/name', a => /^Hedge Fund$/.test(a.label))
  run(g, 'rd')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => a.card === agent.uid || /trash/i.test(a.label))
  pick(g, 'reboot_human_rights_riot/hq', '#target')
  assert.equal(agent.counters.power, 1)
  assert.equal(g.corp.hand.length, 4)
  assert.equal(g.runner.credits, 20)
})

test('Turning Wheel adds an access only if the chosen server matches the breach', () => {
  for (const server of ['hq', 'rd']) {
    const id = 'the_turning_wheel'
    const g = deal([id], [], { rigPower: { [id]: 2 }, servers: walls }, 'sure_gamble', 'offworld_office')
    run(g, 'rd')
    paid(g, id)
    pick(g, id + '/server', server)
    ready(g)
    assert.equal(g.runner.points, server === 'rd' ? 4 : 2)
    assert.ok(!installed(g, id).counters.power)
  }
})

test('With a tag, Counter Surveillance pays even if the Runner accesses zero cards', () => {
  for (const server of ['archives', 'hq', 'rd']) {
    const id = 'counter_surveillance'
    const g = deal(
      [id],
      ['jarogniew_mercs'],
      { corp: { discard: ['offworld_office', 'ice_wall'] } },
      'sure_gamble',
      'project_atlas',
    )
    act(g, 'jarogniew_mercs', 'play')
    act(g, id)
    pick(g, id + '/server', server)
    pick(g, id + '/count', server === 'hq' ? '#zero' : '#positive')
    assert.ok(g.flags['success:' + server])
    assert.equal(g.decisionState().choice.choose, server === 'hq' ? 'action' : 'access')
    if (server === 'archives') pick(g, id + '/access', a => /Offworld Office/i.test(a.label))
    if (server === 'rd') pick(g, id + '/access', 'hidden')
    ready(g)
    assert.equal(g.runner.credits, 19)
    assert.equal(g.runner.points, server === 'hq' ? 0 : 2)
  }
})

test('Red Team pays out on a new central and cannot pick the same one again', () => {
  const g = deal([], ['red_team'])
  act(g, 'red_team', 'play')
  act(g, 'red_team')
  pick(g, 'red_team/run-server', a => a.label === 'R&D')
  act(g, 'red_team')
  assert.ok(!actions(g).some(a => a.label === 'R&D'))
  pick(g, 'red_team/run-server', a => a.label === 'HQ')
  ready(g)
  assert.equal(g.runner.credits, 21)
  assert.equal(installed(g, 'red_team').counters.credit, 6)
})

test('Info Bounty pays after breaching the mark and Grifter pays at turn end', () => {
  const g = deal(['info_bounty', 'grifter'])
  ready(g)
  run(
    g,
    centrals.find(s => !!g.flags['mark:' + s])!,
  )
  ready(g)
  assert.equal(g.runner.credits, 22)
  endRunner(g)
  ready(g)
  assert.equal(g.runner.credits, 26)
  endRunner(g)
  ready(g)
  assert.ok(!installed(g, 'grifter'))
})

test('Bhagat, DreamNet and Enhanced Vision resolve on the first successful HQ run', () => {
  const g = deal(['bhagat', 'dreamnet', 'enhanced_vision', 'access_to_globalsec', 'access_to_globalsec'])
  ready(g)
  const top = g.corp.deck[0]
  run(g, 'hq')
  ready(g)
  const log = g.project('runner').log.join(' ')
  assert.match(log, /reveal.*Hedge Fund/i)
  assert.equal(top.zone, 'discard')
  const next = g.corp.deck[0]
  run(g, 'hq')
  ready(g)
  assert.equal(g.corp.deck[0], next)
  assert.equal(g.runner.hand.length, 6)
  assert.equal(g.runner.credits, 21)
})

test('Eru and Manuel turn an Archives run at threat 3 into three R&D accesses', () => {
  const g = deal(
    ['eru_ayase_pessoa', 'manuel_lattes_de_moura'],
    [],
    { corp: { scoredAgenda: 'bellona' } },
    'sure_gamble',
    'hostile_takeover',
  )
  act(g, 'eru_ayase_pessoa')
  ready(g)
  assert.ok(g.flags['success:archives'])
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.points, 3)
})

test('Beatriz switches HQ to R&D, using the newly earned Wake counter for Amelia', () => {
  const id = 'beatriz_friere_gonzalez',
    g = deal([id, 'wake_implant_v2a_jrj', 'the_back', 'amelia_earhart'], [], {}, 'sure_gamble', 'hostile_takeover')
  act(g, id)
  until(g, () => actions(g).some(a => a.mode === 1))
  move(g, a => a.mode === 1)
  ready(g)
  assert.ok(g.flags['success:hq'])
  assert.equal(g.runner.points, 3)
  assert.equal(installed(g, 'the_back').counters.power, 1)
  assert.equal(installed(g, 'amelia_earhart').counters.power, 1)
})

test('Threat 4 and a run event each add credits to Debbie', () => {
  const g = deal([], ['debbie_downtown_moreira', 'dirty_laundry'], { corp: { scoredAgenda: 'vanity_project' } })
  const debbie = act(g, 'debbie_downtown_moreira', 'play')
  assert.equal(debbie.counters.credit, 2)
  act(g, 'dirty_laundry', 'play')
  pick(g, 'dirty_laundry/run-server', a => a.label === 'Archives')
  ready(g)
  assert.equal(debbie.counters.credit, 3)
})

test('At zero liquid credits Penumbral Toolkit can still pay the forced trash cost', () => {
  const g = deal(['neutralize_all_threats', 'cacophony', 'the_twinning'], ['penumbral_toolkit'], {
    ...remote,
    runner: { credits: 2 },
  })
  const kit = act(g, 'penumbral_toolkit', 'play')
  const pad = pads(g)[0]
  run(g, 'remote1')
  ready(g)
  assert.equal(pad.zone, 'discard')
  assert.equal(kit.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(installed(g, 'the_twinning').counters.power, 1)
  assert.equal(installed(g, 'cacophony').counters.power, 1)
})

test('Salsette Slums can remove the accessed card for its trash cost', () => {
  const g = deal(['salsette_slums'], [], remote)
  const pad = pads(g)[0]
  run(g, 'remote1')
  until(g, () => g.decisionState().choice.choose === 'access-card')
  move(g, a => /Remove from game/.test(a.label))
  assert.ok(pad.marks.removed)
  assert.ok(!g.corp.discard.includes(pad))
  assert.equal(g.runner.credits, 16)
})

test('Miss Bones pays for three installed cards and is trashed when empty', () => {
  const servers = ['remote1', 'remote2', 'remote3'].map(id => ({ id, root: ['pad_campaign'] }))
  const g = deal([], ['miss_bones'], { servers, runner: { credits: 2 } })
  const bones = act(g, 'miss_bones', 'play')
  for (const s of servers) {
    run(g, s.id)
    until(g, () => g.decisionState().choice.choose === 'access-card')
    move(g, a => a.access === 'trash')
  }
  assert.equal(bones.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.discard.filter(p => p.id === 'pad_campaign').length, 3)
})

test('Hades and Utopia Shards pair with Nurse Hanh to draw for revealing Archives', () => {
  const g = deal(['hades_shard', 'utopia_shard', 'eden_shard', 'nurse_hanh'])
  act(g, 'eden_shard')
  assert.equal(g.corp.hand.length, 7)
  act(g, 'utopia_shard')
  assert.equal(g.corp.hand.length, 5)
  act(g, 'hades_shard')
  ready(g)
  assert.equal(g.runner.hand.length, 7)
  assert.equal(g.rig.length, 1)
})
