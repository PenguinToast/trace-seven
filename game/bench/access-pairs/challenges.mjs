// Synthetic puzzles. Supply the Stock engine and the Candidate pilot directories.
import assert from 'node:assert/strict'
import { resolve } from 'node:path'

const [stock, candidate] = process.argv.slice(2)
if (!stock || !candidate) throw Error('bun challenges.mjs STOCK_GAME CANDIDATE_GAME')
const { add, fixture, next, play, put, rez } = await import(resolve(stock, 'tests/rulings/rigCases.ts'))
const { decisionView } = await import(resolve(stock, 'tests/ai/pilot.ts'))
const pilots = {
  stock: (await import(resolve(stock, 'ai.ts'))).decide,
  candidate: (await import(resolve(candidate, 'ai.ts'))).decide,
}
const rp = 'jinteki_replicating_perfection', nbn = 'nbn_making_news'
const napd = 'napd_contract', fetal = 'fetal_ai', ikawah = 'ikawah_project'
const lock = 'haarpsichord_studios_entertainment_unleashed', thule = 'thule_subsea_safety_below'
function puzzle(c) {
  const { group, order = 0, clicks, credits, hand = 0, grid } = c
  const pair = group === 'laundry', copy = group === 'ikawah', two = group === 'adaptive'
  const mixed = group === 'take' || group === 'protect'
  const g = fixture(pair || copy ? nbn : two || mixed ? rp : group,
    pair ? 'gabriel_santiago_consummate_professional' : 'kate_mac_mccaffrey_digital_tinker')
  const root = pair ? napd : copy ? ikawah : two ? 'bellona' : group === 'take' ? 'project_atlas' : fetal
  const target = put(g, root, 'new')
  const smaller = two && put(g, 'project_atlas', 'new')
  target.rememberInstalled()
  if (smaller) smaller.rememberInstalled()
  target.counters.advancement = two || copy ? 3 : 2
  if (grid) rez(g, 'old_hollywood_grid', target.server)
  if (pair) add(g, 'dirty_laundry')
  const designs = mixed ? [group === 'take' ? 'priority_requisition' : 'shock', napd, 'hedge_fund']
    : two ? ['breaking_news', napd] : [pair || copy ? root : 'breaking_news']
  if (two || mixed) g.corp.deck.length = 0
  const deck = mixed && order >= 3 ? designs.toReversed() : [...designs]
  deck.unshift(...deck.splice(order % deck.length))
  for (const id of [...deck].reverse()) add(g, id, 'deck')
  if (!mixed && !two) g.lookAtTop('corp', [g.corp.deck[0]], { side: 'runner' })
  if (pair) play(g.draw('corp', 1))
  const list = {}
  for (const f of [...g.corp.hand, ...g.corp.deck, ...g.servers.flatMap(s => s.root)]) list[f.id] = (list[f.id] ?? 0) + 1
  const cards = Object.fromEntries(Object.entries(list).sort())
  g.corp.extraPoints = g.goal - (two || copy ? 3 : 2)
  g.runner.extraPoints = g.goal - (group === 'protect' ? 2 : pair || two ? 4 : copy ? 5 : 3)
  g.runner.deck.length = 0
  g.runner.credits = credits
  g.runner.clicks = clicks
  for (let j = 0; j < hand; j++) add(g, 'sure_gamble')
  g.check()
  return { g, cards, mixed, target, smaller, top: deck[0] }
}

// All scripts use public offers and balances. In particular, neither
// the adaptive destination nor the first movement choice sees the top.
function reference(c, v, { target, smaller }) {
  const { runner: r, actions } = v
  if (v.phase === 'action') {
    const { group } = c
    let move = target.server
    if (group === 'laundry') move = r.clicks > 2 ? 'credit' : r.hand.length ? 'dirty_laundry' : move
    else if (group === 'ikawah') move = r.clicks > 4 ? 'credit' : r.points === r.goal - 5 ? 'rd' : move
    else if (group === 'adaptive') move = r.clicks > 2 ? 'credit' : !v.successfulRun ? 'rd' : r.credits >= 5 ? move : smaller.server
    else if (group !== 'take' && group !== 'protect')
      move = r.points > r.goal - 3 ? 'rd' : r.credits < 2 ? 'credit' : move
    return actions.find(a => a.server === move || a.kind === move || a.id === move)
  }
  if (v.phase === 'movement' && v.run?.server === 'rd' && c.group === 'protect')
    return actions.find(a => a.kind === 'jack-out')
  return actions.find(a => a.access === 'steal') ??
    actions.find(a => a.server === 'hq' || a.kind === 'continue' || a.card === target.uid || a.access === 'leave' ||
      c.group === thule && a.answer === !r.hand.length)
}

function trial(c, choose) {
  const setup = puzzle(c), { g, mixed, cards, top } = setup
  const moves = [], memory = {}
  let initial
  function answer(d) {
    if (d.side === 'corp') {
      if (mixed) assert(d.options.every(a => a.kind === 'continue' || a.kind === 'pass'))
      return next(d)
    }
    const v = decisionView(g, d)
    if (!initial) {
      assert.equal(v.runner.points, g.runner.extraPoints)
      assert.equal(v.corp.points, g.corp.extraPoints)
      initial = JSON.stringify([v, cards])
    }
    const a = choose(v, memory, cards, setup) ?? v.actions[next(d)]
    moves.push(a.label)
    return v.actions.indexOf(a)
  }
  try {
    if (mixed) play(g.clickActions('runner').find(a => a.server === 'rd').exec(), answer)
    while (g.runner.clicks && !g.winner) {
      const options = g.clickActions('runner')
      const a = options[answer({ side: 'runner', phase: 'action', options })]
      if (!a.exec || a.kind === 'end-turn') break
      play(a.exec(), answer)
    }
  } catch (err) { if (!g.winner) throw err }
  return { initial, top, result: { win: g.winner === 'runner', flat: g.winner === 'corp', moves } }
}

function* cases() {
  for (const clicks of [1, 2, 3]) {
    for (const credits of [2, 3, 4, 5, 6]) {
      yield { group: 'laundry', clicks, credits, feasible: clicks >= 2 && clicks + credits >= 6 }
      for (const order of [0, 1])
        yield { group: 'adaptive', clicks, credits, order, feasible: clicks >= 2 && clicks + credits >= (order ? 6 : 7) }
    }
    for (const credits of [1, 2, 4]) for (const hand of [2, 3, 4])
      for (const group of ['jinteki_personal_evolution', lock, thule])
        yield { group, clicks, credits, hand, feasible: group !== lock && clicks >= 2 && credits + clicks >= 4 &&
          (hand >= 3 || group === thule && clicks === 3 && credits >= 4) }
  }
  for (const clicks of [3, 4, 5]) for (const credits of [3, 4, 5]) for (const grid of [false, true])
    yield { group: 'ikawah', clicks, credits, grid, feasible: clicks >= 4 && clicks + credits >= 8 }
  for (const group of ['take', 'protect']) for (let order = 0; order < 6; order++)
    yield { group, hand: 2, clicks: 2, credits: 4, order }
}

// Each fork starts from the same seat. The exact solver uses one answer
// per menu until new observations separate the worlds.
class Menu extends Error {
  constructor(v, list) { super(); this.view = JSON.stringify([v, list]); this.actions = v.actions }
}
function solve(worlds, path = []) {
  const groups = new Map()
  let wins = 0
  assert(path.length < 20)
  for (const c of worlds) {
    let i = 0
    try {
      wins += Number(trial(c, (v, _, list) => {
        if (i === path.length) throw new Menu(v, list)
        return v.actions[path[i++]]
      }).result.win)
    } catch (menu) {
      if (!(menu instanceof Menu)) throw menu
      if (!groups.has(menu.view)) groups.set(menu.view, { worlds: [], menu })
      groups.get(menu.view).worlds.push(c)
    }
  }
  for (const { worlds, menu } of groups.values()) {
    const next = menu.actions.map((a, i) => [a.kind, solve(worlds, [...path, i])])
    if (!path.length) {
      assert.equal(worlds.length, 6)
      console.log(JSON.stringify({ group: worlds[0].group, options: Object.fromEntries(next), worlds: 6 }))
    }
    wins += Math.max(...next.map(t => t[1]))
  }
  return wins
}

const rows = [...cases()], views = new Map()
for (const c of rows) {
  const { order, feasible, ...position } = c
  const { initial, result, top } = trial(c, (v, _, list, setup) => reference(c, v, setup))
  const key = JSON.stringify(position)
  if (!views.has(key)) views.set(key, initial)
  assert.equal(initial, views.get(key))
  assert.equal(result.win, feasible ?? (c.group === 'protect' || top !== 'hedge_fund'), key)
  const record = { ...c, top, reference: result }
  for (const [name, decide] of Object.entries(pilots)) {
    const actual = trial(c, (v, mem, list) => decide(v, 'hard', mem, list).action)
    assert.equal(actual.initial, initial)
    record[name] = actual.result
  }
  console.log(JSON.stringify(record))
}
for (const group of ['take', 'protect']) solve(rows.filter(c => c.group === group))
