import assert from 'node:assert/strict'
import test from 'node:test'
import { boardMoves } from '../../boardMoves.ts'
import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'
import type { Action, ArchivesPlan } from '../../types.ts'
import { add, install, live } from '../rulings/corpRulingsHelpers.ts'
import { breach } from './archivesFixture.ts'
import { reopen } from './restore.ts'

// As on the server, apply each ordinary key before requesting the next.
function execute(g: Match, picks: ArchivesPlan) {
  const moves: Action[] = []
  const archives = { quote: g.project('runner').archivesQuote!, picks }
  for (const { key, plan } of boardMoves(g, picks[0].key, { archives })) {
    const action = g.project('runner').actions.find(a => a.key === key)
    if (!action) throw Error('No matching Runner action')
    moves.push(action)
    g.apply('runner', key, plan)
  }
  return moves
}

test('Archives Quick picks use the selected physical copies and only count actual accesses', () => {
  const { g, run, tools: [spare, remove, host], cards: [a, b, c, d, e], pick } =
    breach(['archives_interface', 'archives_interface', 'heliamphora'],
      ['hedge_fund', 'hedge_fund', 'hedge_fund', 'project_atlas', 'offworld_office'])
  const moves = execute(g, [pick(b, remove), pick(c), pick(a, host)])
  assert.deepEqual(moves.filter(m => m.pickPurpose === 'access').map(m => m.card), [b.uid, c.uid, a.uid])
  assert.deepEqual(g.hosted(host), [a])
  assert.equal(b.marks.removed, 1)
  assert.equal(c.zone, 'discard')
  assert.ok(remove.marks.breach && !spare.marks.breach)
  assert.equal(run.accessed, 1)
  assert.equal(g.runner.points, 0)
  assert.deepEqual(g.project('runner').actions.filter(o => o.pickPurpose === 'access').map(o => o.card).sort(), [d.uid, e.uid].sort())
})

test('Cupellation takes the chosen non-agenda for 1₡ and Film Critic hosts an agenda without its steal cost', () => {
  const { g, run, tools: [spare, cup, film], cards: [a, b, c], pick, access } =
    breach(['cupellation', 'cupellation', 'film_critic'],
      ['hedge_fund', 'hedge_fund', 'bellona', 'offworld_office', 'project_atlas'])
  const before = g.runner.credits
  assert.equal(access(b).archives!.tools.find(t => t.uid === cup.uid)!.price, 1)
  assert.ok(!access(c).archives!.tools.some(t => t.id === cup.id))
  assert.ok(!access(b).archives!.tools.some(t => t.uid === film.uid))
  execute(g, [pick(b, cup), pick(c, film)])
  assert.deepEqual(g.hosted(cup), [b])
  assert.deepEqual(g.hosted(spare), [])
  assert.deepEqual(g.hosted(film), [c])
  assert.equal(g.runner.credits, before - 1)
  assert.equal(g.runner.points, 0)
  assert.equal(run.accessed, 2)
  assert.deepEqual(access(a).archives!.tools.map(t => t.uid), [spare.uid])
})

test('Hosting discarded cards never triggers Maw or Aeneas Informant. An Archives root upgrade still triggers both.', () => {
  let root!: Piece
  const { g, run, tools: [cup, film, , informant, spare], cards: [asset, agenda], pick, access } =
    breach(['cupellation', 'film_critic', 'maw', 'aeneas_informant', 'cupellation'],
      ['pad_campaign', 'project_atlas', 'ice_wall'], g => { root = live(g, 'crisium_grid', 'archives') })
  const count = g.corp.hand.length
  execute(g, [pick(asset, cup), pick(agenda, film)])
  assert.deepEqual(g.hosted(cup), [asset])
  assert.deepEqual(g.hosted(film), [agenda])
  assert.equal(run.accessed, 2)
  assert.equal(g.runner.credits, 4)
  assert.equal(g.corp.hand.length, count)
  g.apply('runner', access(root).key)
  const old = reopen(g)
  Reflect.deleteProperty(old, 'accessedRoot') // Earlier saves omitted the root outside of missions.
  for (const game of [g, reopen(g), reopen(old)]) {
    const take = (f: (a: Action) => boolean) => game.apply('runner', game.project('runner').actions.find(f)!.key)
    take(a => a.accessSource === spare.id)
    const queue = game.project('runner')
    assert.deepEqual(queue.actions.filter(a => a.trigger).map(a => a.id).sort(), ['aeneas_informant', 'maw'])
    take(a => a.id === informant.id)
    take(a => a.answer === true)
    assert.equal(game.hosted(game.rig.find(p => p.uid === spare.uid)!)[0].id, root.id)
    assert.equal(game.runner.credits, 4)
    assert.equal(game.corp.hand.length, count - 1)
  }
})

test('Quick picks reject duplicate assignments, ineligible sources and hidden root cards before the first access', () => {
  const { g, run, tools: [cup, film], cards: [a, b, c], pick } =
    breach(['cupellation', 'film_critic'], ['hedge_fund', 'hedge_fund', 'project_atlas', 'offworld_office'],
      g => { install(g, 'ash_2x3zb9cy', 'archives') })
  const before = g.project('runner')
  const hidden = before.actions.find(o => o.pickPurpose === 'access' && !o.id)!
  assert.ok(hidden && !hidden.archives)
  for (const other of [
    pick(a), pick(b, cup), pick(b, film), pick(c, cup),
    { key: hidden.key }, { ...pick(b), source: c.uid }, { key: 'invalid' },
  ]) {
    assert.throws(() => execute(g, [pick(a, cup), other]))
    assert.equal(run.accessed, 0)
    assert.deepEqual(g.hosted(cup), [])
    assert.equal(g.runner.credits, before.runner.credits)
    assert.deepEqual(g.project('runner').actions, before.actions)
  }
  const used = [pick(a, cup)]
  execute(g, used)
  assert.throws(() => execute(g, used))
  assert.equal(g.runner.credits, before.runner.credits - 1)
  assert.deepEqual(g.hosted(cup), [a])
})

test('Two Cupellations cannot spend the same last credit and an empty pool disables the second offer', () => {
  const { g, run, tools: [first, second], cards: [a, b], pick, access } =
    breach(['cupellation', 'cupellation', 'archives_interface'], ['ice_wall', 'hedge_fund', 'hedge_fund'],
      g => { g.runner.credits = 1 })
  assert.throws(() => execute(g, [pick(a, first), pick(b, second)]))
  assert.equal(run.accessed, 0)
  assert.equal(g.runner.credits, 1)
  execute(g, [pick(a, first)])
  assert.deepEqual(g.hosted(first), [a])
  assert.equal(g.runner.credits, 0)
  assert.ok(!access(b).archives!.tools.some(t => t.uid === second.uid))
  assert.throws(() => execute(g, [pick(b, second)]))
  assert.equal(b.zone, 'discard')
  assert.equal(run.accessed, 1)
})

test('Quick access steals a free agenda and honors the next paid host assignment', () => {
  const { g, tools: [film, cup], cards: [agenda, op], pick, access } =
    breach(['film_critic', 'cupellation'], ['project_atlas', 'hedge_fund', 'ice_wall'])
  assert.equal(access(agenda).archives!.steal, true)
  execute(g, [pick(agenda), pick(op, cup)])
  assert.deepEqual(g.runner.scored, [agenda])
  assert.equal(g.runner.points, 2)
  assert.deepEqual(g.hosted(film), [])
  assert.deepEqual(g.hosted(cup), [op])
  assert.equal(g.runner.credits, 4)
})

test('Using the last Cupellation leaves automatic accesses intact and continues through two free steals', () => {
  const { g, run, tools: [cup], cards: [ice, op, a, b], pick } =
    breach(['cupellation'], ['ice_wall', 'hedge_fund', 'project_atlas', 'project_atlas'])
  execute(g, [pick(ice, cup), pick(op), pick(a), pick(b)])
  assert.deepEqual(g.hosted(cup), [ice])
  assert.equal(g.runner.credits, 4)
  assert.deepEqual(g.runner.scored, [a, b])
  assert.equal(g.runner.points, 4)
  assert.equal(op.zone, 'discard')
  assert.equal(run.accessed, 4)
  assert.ok(!g.run)
})

for (const paid of [true, false]) test(`Quick access pauses for ${paid ? 'an extra steal cost' : 'effects on stealing a free agenda'} and drops subsequent assignments`, () => {
  const { g, tools: [film, cup], cards: [agenda, a, b], pick, access } =
    breach(['film_critic', 'cupellation', ...(paid ? [] : ['human_first'])],
      [paid ? 'napd_contract' : 'project_atlas', 'hedge_fund', 'ice_wall'])
  assert.ok(!access(agenda).archives!.safe)
  execute(g, [pick(agenda), pick(a, cup)])
  const steal = g.project('runner').actions.find(a => a.access === 'steal')!
  assert.equal(steal.creditCost, paid ? 4 : 0)
  assert.equal(g.runner.credits, 5)
  assert.deepEqual(g.hosted(film), [])
  g.apply('runner', steal.key)
  assert.deepEqual(g.runner.scored, [agenda])
  assert.equal(g.runner.credits, paid ? 1 : 7)
  assert.deepEqual(g.hosted(cup), [])
  assert.ok(access(a) && access(b))
})

test('A purge interrupts the plan, and cards added facedown during the breach never get Quick picks', () => {
  const { g, run, tools: [host, remove], cards: [op, trap, agenda], pick, access } =
    breach(['heliamphora', 'archives_interface'], ['hedge_fund', 'cyberdex_virus_suite', 'project_atlas', 'offworld_office'])
  assert.ok(!access(trap).archives!.safe)
  const plan = [pick(op, remove), pick(trap), pick(agenda, host)]
  execute(g, plan)
  const corp = g.project('corp')
  assert.equal(corp.decision, 'corp')
  assert.equal(corp.focus?.uid, trap.uid)
  assert.equal(op.marks.removed, 1)
  assert.equal(run.accessed, 1)
  assert.deepEqual(g.hosted(host), [])
  assert.equal(agenda.zone, 'discard')
  g.apply('corp', corp.actions.find(a => a.answer === true)!.key)
  const hidden = g.project('runner').actions.filter(a => a.pickPurpose === 'access' && !a.id)
  assert.equal(hidden.length, 2)
  assert.ok(hidden.every(a => !a.archives && !a.pickVerb))
  assert.throws(() => execute(g, [{ key: hidden[0].key }]))
  assert.throws(() => execute(g, [plan[2]]))
  assert.equal(run.accessed, 1)
  assert.equal(agenda.zone, 'discard')
})

for (const hudson of [true, false]) test(`${hudson ? 'Hudson’s single access' : 'Manual timing'} keeps Archives access order individual`, () => {
  const { g, run, tools: [host], cards: [a, b], pick, access } = breach(['heliamphora'], ['hedge_fund', 'ice_wall'], g => {
    if (hudson) live(g, 'hudson_1_0', 'archives')
    else g.manualWindows.runner = true
  })
  if (hudson) assert.ok(run.flags.singleAccess)
  assert.ok(!access(a).archives && !access(b).archives)
  assert.throws(() => execute(g, [pick(a), pick(b, host)]))
  assert.equal(run.accessed, 0)
  g.apply('runner', access(a).key)
  const answer = g.project('runner').actions.find(a => a.answer === false)!
  g.apply('runner', answer.key)
  assert.equal(run.accessed, 1)
  assert.equal(b.zone, 'discard')
  assert.ok(!g.hosted(host).length)
})

test('Esca can consume the credit for a later assignment without spending that credit twice', () => {
  const { g, run, tools: [cup], cards: [esca, a], pick, access } =
    breach(['cupellation', 'archives_interface'], ['esca', 'ice_wall', 'project_atlas'],
      g => { g.runner.credits = 1 })
  const plan = [pick(esca), pick(a, cup)]
  execute(g, plan)
  assert.equal(g.runner.credits, 0)
  assert.equal(run.accessed, 1)
  assert.deepEqual(g.hosted(cup), [])
  assert.ok(!access(a).archives!.tools.some(t => t.uid === cup.uid))
})

test('Shock drawing new cards through I’ve Had Worse ends the Quick picks even when there is no damage prompt', () => {
  const { g, run, tools: [remove], cards: [shock, agenda], pick, access } =
    breach(['archives_interface'], ['shock', 'project_atlas', 'hedge_fund'], g => {
      for (const p of [...g.runner.hand]) g.move(p, 'deck')
      add(g, 'ive_had_worse')
    })
  const top = g.runner.deck.slice(0, 3)
  execute(g, [pick(shock), pick(agenda, remove)])
  assert.deepEqual(g.runner.hand, top)
  assert.ok(g.runner.discard.some(p => p.id === 'ive_had_worse'))
  assert.equal(run.accessed, 1)
  assert.equal(agenda.zone, 'discard')
  assert.ok(!remove.marks.breach && access(agenda))
})

test('Wendigo blocks only the named Cupellation. Its other installed copy can still host.', () => {
  const { g, run, tools: [locked, ready], cards: [a], pick, access } =
    breach(['cupellation', 'cupellation'], ['ice_wall', 'hedge_fund'], g => { live(g, 'wendigo', 'archives') })
  assert.ok(run.flags['noUse:' + locked.uid])
  assert.deepEqual(access(a).archives!.tools.map(t => t.uid), [ready.uid])
  assert.throws(() => execute(g, [pick(a, locked)]))
  assert.equal(run.accessed, 0)
  execute(g, [pick(a, ready)])
  assert.deepEqual(g.hosted(ready), [a])
  assert.equal(g.runner.credits, 4)
})

test('Quick hosting does not choose a credit source if manual payment is on', () => {
  const { g, run, tools: [cup, credits, film], cards: [a, b], pick } =
    breach(['cupellation', 'ghost_runner', 'film_critic'], ['ice_wall', 'offworld_office', 'project_atlas'],
      g => { g.manualFunding.runner = true })
  execute(g, [pick(a, cup), pick(b, film)])
  assert.equal(g.project('runner').funding?.cost, 1)
  assert.equal(credits.counters.credit, 3)
  assert.equal(g.runner.credits, 5)
  assert.equal(run.accessed, 1)
  assert.deepEqual(g.hosted(cup), [])
  assert.deepEqual(g.hosted(film), [])
})

test('The last chosen replacement still uses the correct copy when only one access remains', () => {
  const { g, run, tools: [one, two], cards: [a, b], pick, access } =
    breach(['archives_interface', 'archives_interface'], ['hedge_fund', 'hedge_fund'])
  assert.deepEqual(access(a).archives!.tools.map(t => t.uid), [one.uid])
  assert.throws(() => execute(g, [pick(b), pick(a, two)]))
  execute(g, [pick(b), pick(a, one)])
  assert.equal(a.marks.removed, 1)
  assert.equal(b.zone, 'discard')
  assert.equal(run.accessed, 1)
  assert.ok(one.marks.breach && !two.marks.breach)
})

test('The final Archives row keeps its live Access, Host and Remove choices across a restore', () => {
  const { g, tools: [cup, remove], cards: [agenda, op], pick, access } =
    breach(['cupellation', 'archives_interface'], ['offworld_office', 'hedge_fund'])
  const stale = g.project('runner').archivesQuote!
  execute(g, [pick(agenda)])
  const last = access(op)
  assert.equal(g.run!.accessed, 1)
  assert.equal(g.runner.points, 2)
  assert.deepEqual(last.archives!.tools.map(t => t.action).sort(), ['host', 'remove'])
  assert.throws(() => boardMoves(g, last.key, { archives: { quote: stale, picks: [pick(op)] } }).next())
  for (const tool of [cup, remove, undefined]) {
    const saved = reopen(g)
    saved.upgradeMenu('archives', 0, 'test')
    assert.equal(saved.project('runner').archivesQuote, g.project('runner').archivesQuote)
    assert.equal(saved.project('corp').archivesQuote, undefined)
    const run = saved.run!, copy = saved.corp.discard.find(c => c.uid === op.uid)!
    execute(saved, [pick(op, tool)])
    assert.ok(!saved.run)
    assert.equal(run.accessed, tool === remove ? 1 : 2)
    assert.equal(!!copy.marks.removed, tool === remove)
    assert.equal(copy.host?.uid, tool === cup ? cup.uid : undefined)
  }
})

test('An older Archives recording still goes straight to the last replacement question', () => {
  const { g, cards: [agenda], pick } = breach(['archives_interface'], ['offworld_office', 'hedge_fund'],
    game => { Object.assign(game, { cardPoolVersion: 9 }) })
  const saved = reopen(g)
  saved.upgradeMenu('archives', 0, 'test')
  const moves = execute(g, [pick(agenda)])
  for (const move of moves) saved.apply('runner', move.key)
  const last = saved.project('runner')
  assert.equal(last.archivesQuote, undefined)
  assert.equal(last.focus?.id, 'archives_interface')
  assert.ok(last.actions.some(o => o.answer === true))
  assert.deepEqual(last.actions, g.project('runner').actions)
})

test('Spending the last host leaves a free steal available but never pays an extra steal cost', () => {
  for (const paid of [false, true]) {
    const { g, tools: [cup], cards: [op, agenda], pick, access } =
      breach(['cupellation'], ['hedge_fund', paid ? 'napd_contract' : 'offworld_office'])
    execute(g, [pick(op, cup)])
    const last = access(agenda).archives!
    assert.equal(last.safe, !paid)
    assert.equal(!!last.steal, !paid)
    assert.deepEqual(last.tools, [])
    execute(g, [pick(agenda)])
    assert.equal(g.runner.credits, 4)
    if (paid) {
      assert.equal(g.runner.points, 0)
      assert.equal(g.project('runner').actions.find(o => o.access === 'steal')?.creditCost, 4)
    } else {
      assert.equal(g.runner.points, 2)
      assert.ok(!g.run)
    }
  }
})

test('A competing Immolation Script interrupts a quick access before the Runner orders replacement effects', () => {
  const { g, run, tools: [remove], cards: [ice, op], pick, access } =
    breach(['archives_interface'], ['ice_wall', 'hedge_fund', 'project_atlas'],
      g => { live(g, 'ice_wall', 'hq') }, 'immolation_script')
  assert.ok(!access(ice).archives!.safe)
  execute(g, [pick(op), pick(ice)])
  const v = g.project('runner')
  assert.ok(v.reaction?.ordering)
  assert.deepEqual(v.actions.filter(a => a.trigger).map(a => a.id).sort(), ['archives_interface', 'immolation_script'])
  assert.equal(ice.zone, 'discard')
  assert.equal(run.accessed, 1)
  assert.ok(!remove.marks.breach)
  assert.equal(g.servers.find(s => s.id === 'hq')!.ice.length, 1)
})

test('Old Hollywood Grid denies a steal without preventing Film Critic from hosting the next agenda', () => {
  const { g, run, tools: [film], cards: [a, b], pick } =
    breach(['film_critic', 'archives_interface'], ['project_atlas', 'offworld_office', 'hedge_fund'],
      g => { live(g, 'old_hollywood_grid', 'archives') })
  execute(g, [pick(a)])
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.points, 0)
  assert.equal(run.accessed, 1)
  execute(g, [pick(b, film)])
  assert.deepEqual(g.hosted(film), [b])
  assert.equal(g.runner.points, 0)
  assert.equal(run.accessed, 2)
})
