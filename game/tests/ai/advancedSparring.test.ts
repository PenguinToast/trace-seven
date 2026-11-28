import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import type { Side } from '../../types.ts'
import { exercise, pass, start, step } from '../rulings/corpRulingsHelpers.ts'

// Arrange real copies from the presets so the policies see a consistent decklist.
function hand(g: Match, side: Side, ...ids: string[]) {
  for (const card of g[side].hand.slice()) g.move(card, 'deck')
  return ids.map(id => {
    const card = g[side].deck.find(c => c.id === id)
    assert.ok(card, 'Missing ' + id)
    g.move(card, 'hand')
    return card
  })
}

function runnerTurn(g: Match) {
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  while (g.project('runner').phase !== 'action') step(g, 'continue')
}

function respond(g: Match, side: Side, memory: Memory = {}) {
  const v = g.project(side)
  g.apply(side, choose(v, 'hard', memory))
}

function autoplayUntil(g: Match, done: () => boolean) {
  const memory = { corp: {}, runner: {} }
  for (let n = 0; !done() && n < 40 && !g.winner; n++)
    respond(g, g.actingSeat, memory[g.actingSeat])
  assert.ok(done(), g.project('corp').log.slice(-8).join('\n'))
}

test('Esa draws before installing Marrow as her last card, then gets the sabotage', () => {
  const g = new Match('marrow safety', library['adv-nbn'], library['adv-anarch'])
  start(g)
  hand(g, 'corp', 'palisade')
  const [marrow] = hand(g, 'runner', 'marrow')
  g.runner.credits = 10
  runnerTurn(g)
  respond(g, 'runner')
  assert.equal(g.runner.hand.length, 2)
  assert.ok(g.runner.hand.includes(marrow))
  autoplayUntil(g, () => g.corp.discard.length === 2)
  assert.ok(g.project('runner').rig.some(t => t.uid === marrow.uid))
  assert.equal(g.runner.core, 1)
  assert.ok(!g.winner)
})

test('Mutual Favor keeps Begemot in hand when installing it would flatline the Runner', () => {
  const g = new Match('begemot safety', library['adv-nbn'], library['adv-anarch'])
  start(g)
  hand(g, 'corp', 'palisade')
  const [favor] = hand(g, 'runner', 'mutual_favor')
  g.runner.credits = 10
  runnerTurn(g)
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!
  g.apply('runner', run.key)
  autoplayUntil(g, () => !g.run)
  step(g, 'play', favor)
  const begemot = g.runner.deck.find(t => t.id === 'begemot')!
  step(g, 'select', begemot)
  respond(g, 'runner')
  assert.deepEqual(g.runner.hand, [begemot])
  assert.ok(!g.winner)
})

test('Arissana finds Gauss mid-encounter via Self-modifying Code and keeps it after the run', () => {
  const g = new Match('wet paint', library['adv-weyland'], library['adv-shaper'])
  start(g)
  const [wall, agenda] = hand(g, 'corp', 'maskirovka', 'greenmail')
  const [smc] = hand(g, 'runner', 'self_modifying_code', 'conduit')
  exercise(g.install(wall, 'hq', Infinity))
  exercise(g.rez(wall, Infinity))
  g.runner.credits = 6
  runnerTurn(g)
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', run.key)
  const memory = {}
  for (let i = 0; i < 20 && g.run; i++) respond(g, 'runner', memory)
  assert.ok(!g.run)
  assert.equal(smc.zone, 'discard')
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.credits, 0)
  assert.equal(g.rig[0].id, 'gauss')
})

test('Simulchip trades a search program for the one affordable answer during an encounter', () => {
  const g = new Match('heap rescue', library['adv-weyland'], library['adv-shaper'])
  start(g)
  const [wall, agenda] = hand(g, 'corp', 'maskirovka', 'greenmail')
  const [chip, code, gauss, decoder] = hand(g, 'runner', 'simulchip', 'self_modifying_code', 'gauss', 'euler')
  exercise(g.install(wall, 'hq', Infinity))
  exercise(g.rez(wall, Infinity))
  g.move(gauss, 'discard')
  g.move(decoder, 'discard')
  g.runner.credits = 3
  runnerTurn(g)
  step(g, 'play', code)
  step(g, 'play', chip)
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', run.key)
  const memory = {}
  for (let i = 0; i < 20 && g.run; i++) respond(g, 'runner', memory)
  assert.ok(!g.run && g.runner.scored.includes(agenda))
  assert.equal(chip.zone, 'discard')
  assert.equal(code.zone, 'discard')
  assert.equal(gauss.zone, 'installed')
  assert.equal(g.runner.credits, 0)
})

test('Mercury bypasses twice on S-Dobrado, derezzes ice with Capybara and accesses twice', () => {
  const g = new Match('blind spot', library['adv-weyland'], library['adv-criminal'])
  start(g)
  const [inner, outer] = hand(g, 'corp', 'maskirovka', 'afshar', 'greenmail', 'greenmail')
  const [capybara, event] = hand(g, 'runner', 'capybara', 's_dobrado')
  for (const ice of [inner, outer]) {
    exercise(g.install(ice, 'hq', Infinity), pass)
    exercise(g.rez(ice, Infinity))
  }
  exercise(g.install(capybara, undefined, Infinity))
  g.corp.points = g.corp.extraPoints = 4
  runnerTurn(g)
  step(g, 'play', event)
  const hq = g.project('runner').actions.find(a => a.server === 'hq' || a.mode === 'hq')!
  g.apply('runner', hq.key)
  const memory = {}
  for (let i = 0; i < 20 && g.run; i++) respond(g, 'runner', memory)
  assert.ok(!g.run)
  assert.equal(g.runner.scored.length, 2)
  assert.equal(g.runner.clicks, 2)
  assert.ok(capybara.marks.removed)
  assert.ok(inner.rezzed && !outer.rezzed)
})

test('Mercury plans a second bypass on the last click only while Swift can refund the click', () => {
  for (const spent of [false, true]) {
    const g = new Match('swift entry', library['adv-weyland'], library['adv-criminal'])
    start(g)
    const ice = hand(g, 'corp', 'maskirovka', 'afshar', 'tree_line', 'tree_line', 'tree_line', 'greenmail', 'greenmail')
    for (const [i, card] of ice.slice(0, 5).entries()) {
      exercise(g.install(card, i < 2 ? 'hq' : 'rd', Infinity), pass)
      exercise(g.rez(card, Infinity))
    }
    const [swift, event] = hand(g, 'runner', 'swift', 's_dobrado', 'capybara', 'reprise', ...(spent ? ['tread_lightly'] : []))
    exercise(g.install(swift, undefined, Infinity))
    g.runner.credits = 10
    g.corp.points = g.corp.extraPoints = 4
    runnerTurn(g)
    if (spent) {
      step(g, 'play', g.runner.hand.find(t => t.id === 'tread_lightly'))
      const archives = g.project('runner').actions.find(a => a.server === 'archives' || a.mode === 'archives')!
      g.apply('runner', archives.key)
      autoplayUntil(g, () => !g.run)
      assert.equal(g.runner.clicks, 4)
    }
    for (let i = 0; i < 3; i++) step(g, 'credit')
    const memory = {}
    respond(g, 'runner', memory)
    if (spent) {
      assert.ok(g.runner.hand.includes(event))
      continue
    }
    assert.ok(!g.runner.hand.includes(event))
    respond(g, 'runner', memory)
    assert.equal(g.run?.server, 'hq')
    for (let i = 0; i < 20 && g.run; i++) respond(g, 'runner', memory)
    assert.equal(g.runner.scored.length, 2)
    assert.equal(g.runner.clicks, 0)
  }
})

test('At every difficulty, draw before a lethal faceup access and save the last click to clear Bangun’s tag', () => {
  for (const level of ['easy', 'medium', 'hard'] as const) {
    const g = new Match('controlled demolition', library['adv-weyland'], library['adv-shaper'])
    start(g)
    const [agenda] = hand(g, 'corp', 'greenmail')
    hand(g, 'runner', 'gauss')
    exercise(g.install(agenda, 'new'))
    assert.ok(agenda.faceup)
    runnerTurn(g)
    const memory = {}
    const act = () => g.apply('runner', choose(g.project('runner'), level, memory))
    act()
    assert.equal(g.runner.hand.length, 2)
    step(g, 'credit')
    const go = g.project('runner').actions.find(a => a.kind === 'run' && a.server === agenda.server)!
    g.apply('runner', go.key)
    for (let i = 0; g.run && i < 15; i++) act()
    assert.ok(g.runner.scored.includes(agenda))
    assert.equal(g.runner.tags, 1)
    act()
    assert.equal(g.runner.tags, 0)
  }
})

test('Epiphany leaves Kingmaking below the draws, then scores it with The Holo Man for 3 points', () => {
  const g = new Match('prime time', library['adv-nbn'], library['adv-criminal'])
  const [holo, funds, king, small, ice] =
    hand(g, 'corp', 'the_holo_man', 'federal_fundraising', 'kingmaking', 'oracle_thinktank', 'ping')
  exercise(g.install(holo, 'new', Infinity))
  exercise(g.install(funds, 'new', Infinity))
  exercise(g.rez(funds, Infinity))
  for (const t of [ice, small, king]) {
    g.move(t, 'deck')
    g.corp.deck.splice(g.corp.deck.indexOf(t), 1)
    g.corp.deck.unshift(t)
  }
  g.corp.identity.counters.power = 1
  g.corp.credits = 7
  step(g, 'keep')
  step(g, 'keep')
  autoplayUntil(g, () => g.corp.points === 3 || g.active === 'runner')
  assert.ok(g.corp.scored.includes(king) && g.corp.scored.includes(small))
  assert.equal(g.corp.credits, 0)
})

test('Architect moves Adrian Seis from R&D to protect a newly installed agenda before the Runner acts', () => {
  const g = new Match('seis', library['adv-jinteki'], library['adv-criminal'])
  start(g)
  const [seis, agenda] = hand(g, 'corp', 'adrian_seis', 'fujii_asset_retrieval')
  exercise(g.install(seis, 'rd', Infinity))
  exercise(g.install(agenda, 'new', Infinity))
  autoplayUntil(g, () => g.active === 'runner')
  assert.ok(seis.rezzed)
  assert.equal(seis.server, agenda.server)
})

test('AU Co. feeds Anemone a 3-pointer on the last click and skips its filter to score Regenesis', () => {
  const g = new Match('gene bank', library['adv-jinteki'], library['adv-criminal'])
  start(g)
  const [anemone, regenesis, fujii] = hand(g, 'corp', 'anemone', 'regenesis', 'fujii_asset_retrieval', 'hedge_fund')
  exercise(g.install(anemone, 'hq', Infinity))
  exercise(g.install(regenesis, 'new', Infinity))
  runnerTurn(g)
  for (let n = 0; n < 3; n++) step(g, 'credit')
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!
  g.apply('runner', run.key)
  autoplayUntil(g, () => !g.run)
  assert.equal(fujii.zone, 'discard')
  assert.ok(g.corp.identity.counters.power >= 2)
  autoplayUntil(g, () => g.corp.points >= 4 || g.turn >= 3)
  assert.ok(g.corp.scored.includes(regenesis) && g.corp.scored.includes(fujii))
  assert.equal(g.corp.points, 4)
})

test('Bangun rezzes Malapert before scoring and finds the second End of the Line for a flatline', () => {
  const g = new Match('malapert', library['adv-weyland'], library['adv-criminal'])
  const [vault, greenmail] = hand(g, 'corp', 'malapert_data_vault', 'greenmail', 'end_of_the_line')
  exercise(g.install(vault, 'new', Infinity))
  exercise(g.install(greenmail, vault.server, Infinity), pass)
  greenmail.counters.advancement = 2
  g.runner.tags = 2
  step(g, 'keep')
  step(g, 'keep')
  autoplayUntil(g, () => !!g.winner || g.active === 'runner')
  assert.ok(g.corp.scored.includes(greenmail))
  assert.equal(g.winner, 'corp')
  assert.equal(g.reason, 'Flatline')
})

test('Architect installs a program to pay for the winning SDS steal before taking Bangun damage', () => {
  const g = new Match('drone payment', library['adv-weyland'], library['adv-shaper'])
  start(g)
  const [agenda] = hand(g, 'corp', 'sds_drone_deployment')
  const [conduit] = hand(g, 'runner', 'conduit', 'sure_gamble', 'sure_gamble')
  exercise(g.install(agenda, 'new'))
  g.runner.points = g.runner.extraPoints = 4
  runnerTurn(g)
  step(g, 'credit')
  step(g, 'credit')
  const memory = {}
  respond(g, 'runner', memory)
  assert.ok(g.rig.includes(conduit))
  for (let i = 0; i < 12 && !g.winner; i++) respond(g, 'runner', memory)
  assert.equal(g.winner, 'runner')
  assert.equal(conduit.zone, 'discard')
  assert.ok(g.runner.scored.includes(agenda))
})

test('On the last click, risk tag punishment only for the winning Greenmail or to deny match point', () => {
  for (const leader of [undefined, 'runner', 'corp'] as const) {
    const g = new Match('last click', library['adv-weyland'], library['adv-shaper'])
    start(g)
    const [agenda] = hand(g, 'corp', 'greenmail', 'end_of_the_line')
    hand(g, 'runner', 'unity', 'gauss', 'carmen')
    exercise(g.install(agenda, 'new'))
    if (leader) g[leader].points = g[leader].extraPoints = 6
    runnerTurn(g)
    for (let i = 0; i < 3; i++) step(g, 'credit')
    const memory = {}
    respond(g, 'runner', memory)
    for (let i = 0; i < 12 && g.run && !g.winner; i++) respond(g, 'runner', memory)
    assert.equal(g.runner.scored.includes(agenda), !!leader)
    if (!leader) assert.equal(g.runner.tags, 0)
    if (leader === 'runner') assert.equal(g.winner, 'runner')
  }
})

test('Fund the steal first to both clear Bangun’s tag and hold eight credits when threat reaches four', () => {
  const g = new Match('after the steal0', library['adv-weyland'], library['adv-shaper'])
  start(g)
  const [agenda] = hand(g, 'corp', 'greenmail', 'end_of_the_line')
  hand(g, 'runner', 'unity', 'gauss', 'sure_gamble')
  exercise(g.install(agenda, 'new'))
  g.runner.points = g.runner.extraPoints = 3
  runnerTurn(g)
  step(g, 'credit')
  const memory = {}
  for (let i = 0; i < 18 && (g.runner.clicks || g.run); i++) respond(g, 'runner', memory)
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.tags, 0)
  assert.ok(g.runner.credits >= 8)
})

test('Architect can steal with one credit left and earn the missing credit to clear the tag', () => {
  const g = new Match('cleanup', library['adv-weyland'], library['adv-shaper'])
  start(g)
  const [agenda] = hand(g, 'corp', 'greenmail', 'end_of_the_line')
  hand(g, 'runner', 'unity', 'gauss', 'carmen')
  exercise(g.install(agenda, 'new'))
  g.runner.credits = 0
  runnerTurn(g)
  step(g, 'credit')
  const memory = {}
  for (let i = 0; i < 18 && (g.runner.clicks || g.run); i++) respond(g, 'runner', memory)
  assert.ok(g.runner.scored.includes(agenda))
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, 0)
})
