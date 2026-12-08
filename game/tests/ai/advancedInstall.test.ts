import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, next, play, put } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function turn(g: ReturnType<typeof fixture>, credits: number, clicks = 3, list: Record<string, number> = { sure_gamble: 3 },
  level: 'easy' | 'medium' | 'hard' | number = 'hard', skirmish = true) {
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = credits
  const memory: Memory = {}
  const actions: string[] = []
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side !== 'corp') return next(d)
    const v = decisionView(g, d)
    const key = choose(v, level, memory, level === 'hard' ? list : undefined, skirmish)
    const i = v.actions.findIndex(a => a.key === key)
    const action = v.actions[i]
    actions.push(action.kind + ' ' + (action.id || action.server || action.mode || ''))
    return i
  })
  return actions
}

test('Kakurenbo scores from Archives on the last click without trashing another agenda', () => {
  const g = fixture()
  const target = add(g, 'elivagar_bifurcation', 'discard')
  target.faceup = true
  const spare = add(g, 'send_a_message')
  add(g, 'kakurenbo')
  const actions = turn(g, 2)
  assert.equal(actions[0], 'play kakurenbo')
  assert.equal(target.zone, 'scored')
  assert.equal(spare.zone, 'hand')
  assert.equal(g.corp.clicks, 0)
})

test('Kakurenbo only seeds HQ agendas when changing the install source earns a bonus', () => {
  for (const bonus of [true, false]) {
    const g = fixture()
    put(g, 'palisade', 'new')
    const target = add(g, bonus ? 'stoke_the_embers' : 'offworld_office')
    const spare = add(g, 'hedge_fund')
    add(g, 'kakurenbo')
    const actions = turn(g, 10)
    assert.equal(actions[0] === 'play kakurenbo', bonus)
    if (bonus) {
      assert.equal(target.counters.advancement, 3)
      assert.equal(spare.zone, 'hand')
      assert.equal(g.corp.credits, 10)
    }
  }
})

test('Kakurenbo recovers a long agenda behind ice and leaves it in Archives without a scoring window', () => {
  for (const funded of [true, false]) {
    const g = fixture()
    const ice = put(g, 'palisade', 'new')
    const target = add(g, 'send_a_message', 'discard')
    add(g, 'kakurenbo')
    const actions = turn(g, funded ? 10 : 2)
    assert.equal(actions[0] === 'play kakurenbo', funded)
    if (funded) {
      assert.equal(target.server, ice.server)
      assert.equal(target.counters.advancement, 2)
    } else assert.equal(target.zone, 'discard')
  }
})

test('Mitosis covers the delayed agenda with the saved click and puts an ambush in a separate server', () => {
  const g = fixture('a_teia_ip_recovery')
  const agenda = add(g, 'send_a_message')
  const ice = add(g, 'palisade')
  const ambush = add(g, 'urtica_cipher')
  add(g, 'mitosis')
  const actions = turn(g, 10)
  assert.equal(actions[0], 'play mitosis')
  assert.equal(agenda.zone, 'installed')
  assert.equal(agenda.server, ice.server)
  assert.equal(ambush.zone, 'installed')
  assert.notEqual(ambush.server, agenda.server)
  assert.equal(agenda.counters.advancement, 2)
  assert.equal(ambush.counters.advancement, 2)
})

test('Mitosis declines a delayed agenda without time or credits for its first ice', () => {
  for (const [credits, clicks] of [[3, 3], [10, 2]]) {
    const g = fixture()
    add(g, 'send_a_message')
    add(g, 'palisade')
    add(g, 'mitosis')
    assert.equal(turn(g, credits, clicks).includes('play mitosis'), false)
  }
})

test('Mitosis checks whether a listed fracter is still available to open the new remote', () => {
  for (const spent of [true, false]) {
    const g = fixture()
    add(g, 'send_a_message')
    add(g, 'palisade')
    add(g, 'mitosis')
    add(g, 'sure_gamble')
    if (spent) add(g, 'cleaver', 'discard').faceup = true
    const actions = turn(g, 10, 3, { cleaver: 1, sure_gamble: 3 })
    assert.equal(actions[0] === 'play mitosis', spent)
  }
})

test('A recovered agenda cannot also pay for its own Moon Pool advancement', () => {
  const g = fixture()
  put(g, 'moon_pool', 'new')
  const target = add(g, 'tomorrows_headline', 'discard')
  add(g, 'kakurenbo')
  assert.ok(!turn(g, 8).includes('play kakurenbo'))
  assert.equal(target.zone, 'discard')
})

test('Mitosis saves the spare ice when an existing remote can already score on the same schedule', () => {
  const g = fixture()
  const existing = put(g, 'palisade', 'new')
  const target = add(g, 'send_a_message')
  const spare = add(g, 'palisade')
  const op = add(g, 'mitosis')
  const actions = turn(g, 12)
  assert.equal(actions[0], 'play send_a_message')
  assert.equal(target.server, existing.server)
  assert.equal(target.counters.advancement, 2)
  assert.equal(spare.zone, 'hand')
  assert.equal(op.zone, 'hand')
})

test('Medium and Adaptive can recover a winning agenda without seeing the opposing list', () => {
  for (const [level, skirmish] of [['medium', true], [1.5, true], [2, true], ['easy', true], ['medium', false]] as const) {
    const g = fixture()
    const target = add(g, 'elivagar_bifurcation', 'discard')
    add(g, 'kakurenbo')
    g.corp.points = 6
    turn(g, 2, 3, undefined, level, skirmish)
    assert.equal(target.zone, skirmish && level !== 'easy' ? 'scored' : 'discard')
  }
})

test('Hard checks the points left in Archives after recovery and takes a winning score immediately', () => {
  for (const mode of ['clear', 'residual', 'win'] as const) {
    const g = fixture()
    const ice = add(g, 'palisade')
    add(g, 'kakurenbo')
    const target = add(g, 'elivagar_bifurcation', 'discard')
    if (mode !== 'clear') add(g, 'send_a_message', 'discard')
    g.runner.points = 5
    if (mode === 'win') g.corp.points = g.project('corp').corp.goal - 1
    const actions = turn(g, 12)
    if (mode === 'residual') {
      assert.equal(actions[0], 'play palisade')
      assert.equal(ice.server, 'archives')
    } else {
      assert.equal(actions[0], 'play kakurenbo')
      assert.equal(target.zone, 'scored')
    }
  }
})

test('Hard protects HQ if the operation and its covering ice would leave only a winning steal', () => {
  for (const exposed of [false, true]) {
    const g = fixture()
    const ice = add(g, 'palisade')
    add(g, 'mitosis')
    add(g, 'send_a_message')
    if (exposed) add(g, 'offworld_office')
    g.runner.points = 5
    const actions = turn(g, 12)
    assert.equal(actions[0], exposed ? 'play palisade' : 'play mitosis')
    if (exposed) assert.equal(ice.server, 'hq')
  }
})

test('Mitosis keeps the second install in HQ when the covering ice would expose a winning steal', () => {
  for (const mode of ['exposed', 'protected', 'nonlethal']) {
    const g = fixture()
    if (mode === 'protected') put(g, 'palisade', 'hq')
    g.addToScore(add(g, 'send_a_message'), 'corp')
    g.addToScore(add(g, 'offworld_office'), 'runner')
    if (mode !== 'nonlethal') g.addToScore(add(g, 'offworld_office'), 'runner')
    g.check()
    const ice = add(g, 'palisade')
    add(g, 'mitosis')
    const target = add(g, 'send_a_message')
    const prize = add(g, 'offworld_office')
    const income = add(g, 'regolith_mining_license')
    assert.equal(turn(g, 12)[0], 'play mitosis')
    assert.equal(target.zone, 'installed')
    assert.equal(ice.server, target.server)
    assert.equal(prize.zone, 'hand')
    assert.equal(income.zone, mode === 'exposed' ? 'hand' : 'installed')
  }
})

test('A winning Archives access can wait only when the Corp scores the winning points first', () => {
  for (const win of [false, true]) {
    const g = fixture()
    const ice = add(g, 'palisade')
    add(g, 'send_a_message', 'discard')
    const target = add(g, 'elivagar_bifurcation')
    g.runner.points = 5
    if (win) g.corp.points = g.project('corp').corp.goal - 1
    const actions = turn(g, 12)
    if (win) assert.equal(target.zone, 'scored')
    else {
      assert.equal(actions[0], 'play palisade')
      assert.equal(ice.server, 'archives')
    }
  }
})

test('A visible Arruaceiras Crew can remove Flyswatter but cannot trash a stronger remote Palisade', () => {
  for (const id of ['flyswatter', 'palisade']) {
    const g = fixture()
    put(g, 'arruaceiras_crew')
    add(g, id)
    add(g, 'mitosis')
    add(g, 'send_a_message')
    assert.equal(turn(g, 12)[0] === 'play mitosis', id === 'palisade')
  }
})

test('Hard keeps enough credits to rez the only stop against a winning breach', () => {
  for (const credits of [3, 4, 5]) {
    const g = fixture()
    put(g, 'palisade', 'archives')
    add(g, 'send_a_message', 'discard')
    const target = add(g, 'elivagar_bifurcation')
    g.runner.points = 5
    const actions = turn(g, credits)
    if (credits < 5) assert.equal(actions[0].trim(), 'credit')
    else assert.equal(target.zone, 'scored')
    assert.ok(g.corp.credits >= 3)
  }
})

test('An operation scoring itself takes the win, otherwise it protects a winning Archives steal first', () => {
  for (const win of [true, false]) {
    const g = fixture()
    const ice = add(g, 'palisade')
    add(g, 'backroom_machinations')
    add(g, 'send_a_message', 'discard')
    g.runner.points = 5
    g.runner.tags = 1
    if (win) g.corp.points = g.project('corp').corp.goal - 1
    const actions = turn(g, 8)
    if (win) assert.equal(actions[0], 'play backroom_machinations')
    else {
      assert.equal(actions[0], 'play palisade')
      assert.equal(ice.server, 'archives')
    }
  }
})

test('Reclaiming a stolen point can remove the threat of a winning Archives breach', () => {
  const g = fixture()
  const target = add(g, 'oracle_thinktank')
  g.move(target, 'scored', 'runner')
  for (let i = 0; i < 2; i++) g.move(add(g, 'offworld_office'), 'scored', 'runner')
  add(g, 'palisade')
  add(g, 'ip_enforcement')
  add(g, 'elivagar_bifurcation', 'discard')
  g.runner.tags = 2
  g.runner.points = 5
  assert.equal(turn(g, 12)[0], 'play ip_enforcement')
  assert.ok(g.corp.scored.includes(target))
  assert.equal(g.runner.points, 4)
})

test('Hard installs Moon Pool to finish an agenda without replacing another asset', () => {
  function attempt(credits: number, facedown = true, clicks = 3) {
    const g = fixture()
    const engine = put(g, 'phat_gioan_baotixita', 'new')
    const target = add(g, 'longevity_serum')
    const pool = add(g, 'moon_pool')
    add(g, 'fujii_asset_retrieval')
    add(g, 'fujii_asset_retrieval', 'discard').faceup = !facedown
    const actions = turn(g, credits, clicks)
    if (target.zone === 'scored') {
      assert.equal(engine.zone, 'installed')
      assert.ok(actions.includes('ability ' + pool.id))
    }
    return target.zone
  }
  assert.equal(attempt(4), 'scored')
  assert.equal(attempt(3), 'hand')
  assert.equal(attempt(4, false), 'hand')
  assert.equal(attempt(4, true, 2), 'hand')
})
