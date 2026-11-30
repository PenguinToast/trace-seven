import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { firstHeist, nextHeist, offers, signatures, type Heist } from '../../heist/model.ts'
import { prepTurns } from '../../heist/rules.ts'
import { heistDeal } from '../../heist/setup.ts'
import { add, exercise, install, start, step } from '../rulings/corpRulingsHelpers.ts'

const warehouse = firstHeist('jailbreak', 2, 'subsidy', 'warehouse', 2)
const status = (g: Match) => g.project('runner').heist!

test('A heist shares one Corp list and puts its signature and latest loot in the first grip', () => {
  for (const [i, signature] of signatures.entries()) {
    const security = ([1, 2, 3] as const)[i % 3]
    let h = firstHeist(signature, security, 'subsidy', 'warehouse', i + 1)
    const first = heistDeal(h, 'one heist')
    for (;;) {
      const { corp, runner, setup } = heistDeal(h, 'one heist')
      assert.deepEqual(corp, first.corp)
      assert.equal(Object.values(runner.cards).reduce((a, b) => a + b), 30)
      const g = new Match('deal ' + h.job, corp, runner, { heist: h, setup })
      for (const id of [signature, ...h.loot.slice(-1)]) {
        assert.equal(runner.cards[id], 2)
        assert.ok(g.runner.hand.some(c => c.id === id))
      }
      assert.deepEqual(status(g).intel, [])
      if (h.job === 'hq') {
        assert.equal(g.goal, 7)
        assert.deepEqual(g.servers.filter(s => s.ice.length).map(s => s.id), ['hq', 'rd'].slice(0, security - 1))
        break
      }
      assert.equal(g.active, 'runner')
      assert.equal(g.turn, 1)
      assert.equal(g.runner.clicks, 4)
      assert.deepEqual(g.rig.map(c => c.id), h.attempt === 1 ? ['unity', 'cleaver'] : ['carmen'])
      h = nextHeist(h, offers(h)[0])
    }
  }
})

// Isolate the scenario from random agenda accesses and identity abilities.
function game(heist = warehouse) {
  const corp = { ...decks['starter-corp'], cards: { palisade: 40, urtica_cipher: 1 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('rules', corp, runner, { heist, setup: {
    servers: [{ id: 'remote1', root: ['urtica_cipher'] }],
  } })
  if (heist.job === 'hq') start(g)
  return g
}
function run(g: Match, server: string) {
  const a = g.project('runner').actions.find(o => o.kind === 'run' && o.server === server)!
  g.apply('runner', a.key)
  while (!g.winner) {
    const v = g.project(g.actingSeat)
    if (v.phase === 'action' || v.actions.some(o => o.mode === 'push')) break
    g.apply(v.side, (v.actions.find(o => o.kind === 'continue') ?? v.actions[0]).key)
  }
}
function endTurn(g: Match) {
  const side = g.active
  while (!g.winner && g.active === side) {
    const v = g.project(g.actingSeat)
    const a = v.actions.find(o => ['credit', 'end-turn', 'continue'].includes(o.kind))
    g.apply(v.side, (a ?? v.actions[0]).key)
  }
}
function choose(g: Match, mode: 'extract' | 'push') {
  g.apply('runner', g.project('runner').actions.find(a => a.mode === mode)!.key)
}

test('Warehouse requires Archives before HQ and offers a safe exit after the run resolves', () => {
  const g = game()
  run(g, 'hq')
  assert.equal(status(g).progress, 0)
  run(g, 'archives')
  assert.deepEqual(status(g).targets, ['hq'])
  run(g, 'hq')
  assert.equal(g.run, undefined)
  assert.equal(status(g).progress, 2)
  choose(g, 'extract')
  assert.equal(g.winner, 'runner')
  assert.equal(status(g).bonus, false)
})

test('Lab requires different turns, records only revealed ice, and gives first-timers an automatic exit', () => {
  const g = game(firstHeist('jailbreak', 1, 'surveillance', 'lab', 1))
  run(g, 'rd')
  run(g, 'rd')
  assert.equal(status(g).progress, 1)
  assert.deepEqual(status(g).targets, [])
  assert.deepEqual(status(g).intel, ['palisade'])
  assert.deepEqual(g.project('corp').heist!.intel, [])
  endTurn(g)
  endTurn(g)
  run(g, 'rd')
  assert.equal(g.reason, 'Job complete')
})

test('An extra reward requires surviving the breach after committing to the remote', () => {
  for (const lethal of [true, false]) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    assert.deepEqual(status(g).targets, ['remote1'])
    if (lethal) g.servers.at(-1)!.root[0].counters.advancement = 4
    run(g, 'remote1')
    assert.equal(g.reason, lethal ? 'Flatline' : 'Bonus secured')
    assert.equal(status(g).bonus, !lethal)
  }
})

test('A winning steal grants the bonus only when it came from the committed server', () => {
  for (const server of ['remote1', 'rd']) {
    const g = game()
    run(g, 'archives')
    run(g, 'hq')
    choose(g, 'push')
    g.runner.extraPoints = 5
    if (server === 'rd') add(g, 'offworld_office', 'deck')
    else install(g, 'offworld_office', server)
    run(g, server)
    assert.equal(g.reason, 'Agenda points')
    assert.equal(status(g).bonus, server === 'remote1')
  }
})

test('Lockdown loses the job even after committing to the bonus, but a last-click primary is safe', () => {
  for (const push of [false, true]) {
    const g = game()
    run(g, 'archives')
    if (push) {
      run(g, 'hq')
      choose(g, 'push')
    }
    while (g.turn < prepTurns) {
      endTurn(g)
      endTurn(g)
    }
    if (push) endTurn(g)
    else {
      while (g.runner.clicks > 1) step(g, 'credit')
      run(g, 'hq')
    }
    assert.equal(g.reason, push ? 'Lockdown' : 'Job complete')
  }
})

test('Subsidy discounts only the first ice per turn, and only at fortified headquarters', () => {
  const finale: Heist = { ...warehouse, job: 'hq' }
  for (const h of [warehouse, { ...finale, security: 1 } as const, finale]) {
    const g = game(h)
    const ice = g.corp.hand.slice(0, 2)
    exercise(g.install(ice[0], 'hq', Infinity))
    exercise(g.install(ice[1], 'rd', Infinity))
    g.corp.credits = 10
    for (const p of ice) exercise(g.rez(p))
    assert.equal(g.corp.credits, h === finale ? 6 : 4)
    endTurn(g)
    assert.equal(g.mod('rezCost', ice[0]), h === finale ? -2 : 0)
  }
})

test('Surveillance checks for a successful run at the end of each Runner turn', () => {
  const g = game({ ...warehouse, job: 'hq', rule: 'surveillance' })
  for (const breach of [false, true, false]) {
    endTurn(g)
    const before = g.corp.credits
    if (breach) run(g, 'archives')
    endTurn(g)
    assert.equal(g.corp.credits, before + (breach ? 0 : 2))
  }
})
