// A fixture owns only the deal and wire requests. Rust owns both seats,
// signed choices, timing, receipts and checkpoint restoration.
import assert from 'node:assert/strict'
import { runIce } from '../../decisionLabels.ts'
import { boardMove } from '../../liveMove.ts'
import { native } from '../../rust/rules/driver.mjs'
import { decodeLiveView } from '../../ui/liveMessages.ts'

export const counters = (id, kind, n) => ({ id, counters: { [kind]: n } })
export const hidden = id => ({ id, rezzed: false })
export const rezzed = id => ({ id, rezzed: true })
export const card = id => a => a.id === id
export const proceed = a => a.kind === 'continue'
export const run = server => a => a.kind === 'run' && a.server === server
export const hq = run('hq')

export function position({
  id = 'table', side = 'runner', corp, runner, clicks = side === 'runner' ? 4 : 3, ...board
} = {}) {
  return {
    id, side, clicks, turns: 3, target: { kind: 'points', count: 7 },
    corp: { identity: 'the_syndicate_profit_over_principle', credits: 30,
      deck: ['hedge_fund', 'ice_wall', 'beanstalk_royalties'], ...corp },
    runner: { identity: 'the_catalyst_convention_breaker', credits: 30,
      deck: ['sure_gamble', 'diesel', 'dirty_laundry'], ...runner },
    ...board,
  }
}

export function start(input, options) {
  return puzzleTable(position(input), options)
}

export const remotes = roots => roots.map((card, i) => ({ id: 'remote' + (i + 1), root: [card] }))

// Start-of-turn triggers come from the preceding player's actual end turn.
export function turnStart(side, input) {
  const g = start({ ...input, side, active: side === 'corp' ? 'runner' : 'corp', clicks: 1 })
  g.pick(a => a.kind === 'credit')
  g.pick(a => a.kind === 'end-turn')
  return g
}

export function raid(server, input, options) {
  const game = start(input, options)
  game.pick(run(server))
  return game
}

export const owns = (pile, card) => pile.some(face => face.uid === card.uid)
export const power = (id, n) => counters(id, 'power', n)
export const credit = (id, n) => counters(id, 'credit', n)
export const virus = (id, n) => counters(id, 'virus', n)
export const payment = side => ({ [side]: { stops: { payment: 'always' } } })

export function table(rig, { ice = [], sites = [], flags, corp, active, clicks, ...runner } = {}) {
  return puzzleTable(position({ rig, servers: [{ id: 'hq', ice }, ...sites], flags, active, clicks,
    corp: { credits: 12, ...corp }, runner: { identity: 'chaos_theory_wunderkind', credits: 24, ...runner } }))
}

export function puzzleTable(puzzle, { timing, badPub = 0 } = {}) {
  return script({ seed: 'puzzle/' + puzzle.id, format: 'puzzle', puzzle }, { timing, bad_pub: badPub })
}

export function opening(seed, ...decks) {
  return script({ seed, format: decks[0].format, decks: decks.map(({ identity, cards }) => ({
    identity, copies: Object.entries(cards).flatMap(([id, count]) => Array(count).fill(id)),
  })) })
}

// Different viewport and locale passes replay the exact same signed requests.
// Keep a bounded cache of wire data. Each caller decodes fresh, private views.
const snapshots = new Map()

function script(deal, settings = {}, moves = [], restore = false) {
  function frames(commands) {
    const request = JSON.stringify({ ...deal, interactive: true, choices: [], browser: { ...settings, moves: commands } })
    let response = snapshots.get(request)
    if (restore || !response) {
      const trace = native([], [request]).split('\n')
      assert.equal(trace.length, commands.length + 1)
      response = trace.at(-1)
      if (snapshots.size >= 160) snapshots.delete(snapshots.keys().next().value)
      snapshots.set(request, response)
    }
    const [corp, runner] = JSON.parse(response).map(decodeLiveView)
    return { corp, runner }
  }
  let seats = frames(moves)
  return {
    project: side => seats[side],
    get actingSeat() { return seats.runner.decision },
    get corp() { return seats.corp.corp },
    get runner() { return seats.runner.runner },
    get rig() { return seats.runner.rig },
    get run() { return seats.runner.run },
    get ice() { return runIce(seats.runner) },
    server(id) { return seats.corp.servers.find(server => server.id === id) },
    reopen() { return script(deal, settings, moves.slice(), true) },
    apply(side, key, plan) {
      assert.equal(side, this.actingSeat)
      const move = boardMove(seats[side], key, plan)
      const next = frames([...moves, move])
      moves.push(move)
      seats = next
    },
    pick(test, plan) {
      const side = this.actingSeat
      const offers = seats[side].actions
      const action = offers.find(test)
      assert(action, side + ' missing ' + test + ' in ' + JSON.stringify(offers.map(
        ({ kind, id, mode, server }) => [kind, id, mode, server])))
      this.apply(side, action.key, plan)
      return action
    },
    until(test) {
      for (let i = 0; i < 24; i++) {
        if (test(seats[this.actingSeat])) return
        this.pick(proceed)
      }
      throw Error('No matching window for ' + test)
    },
  }
}

export const reopen = g => g.reopen()
