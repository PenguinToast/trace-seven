import { Match } from '../../engine.ts'
import { cards } from '../../catalog.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import type { Action, Side } from '../../types.ts'

import { actions, branches, move } from './driver.ts'

const corp: Puzzle['corp'] = {
  identity: 'weyland_consortium_building_a_better_world', credits: 20, scored: ['hostile_takeover'],
  hand: ['pad_campaign', 'hostile_takeover', 'ice_wall'],
  deck: ['ice_wall', 'hostile_takeover', 'pad_campaign', ...Array(7).fill('hedge_fund')],
  discard: [{ id: 'hostile_takeover', faceup: false }, { id: 'pad_campaign', faceup: false }, 'hedge_fund', 'ice_wall'],
}
const runner: Puzzle['runner'] = {
  identity: 'kate_mac_mccaffrey_digital_tinker', credits: 12, tags: 2,
  hand: Array(5).fill('sure_gamble'), deck: Array(5).fill('diesel'),
}
const rig = ['daily_casts', 'corroder', 'akamatsu_mem_chip']
function table(side: Side, setup: Partial<Puzzle>) {
  const p = { ...findPuzzle('pressure-test')!, side, active: side, turns: 3, clicks: 3, corp, runner, rig, ...setup }
  const lists = puzzleDecks(p)
  return new Match('agendas', lists.corp, lists.runner, undefined, p)
}
function score(id: string, setup: Partial<Puzzle> = {}) {
  const g = table('corp', {
    ...setup, servers: [
      { id: 'remote1', root: [{ id, counters: { advancement: cards[id].advancement! + 1 } }] },
      { id: 'remote2', root: [{ id: 'pad_campaign', rezzed: true, counters: { power: 1 } }] },
      { id: 'hq', ice: [{ id: 'eli_1_0', rezzed: false }, { id: 'next_bronze', rezzed: true }] },
      ...setup.servers ?? [],
    ],
  })
  g.corp.badPub = 2
  return move(g, a => a.kind === 'score' && a.id === id)
}

type Answer = string | number | boolean | ((a: Action) => boolean)
function choose(g: Match, ...answers: Answer[]) {
  for (const answer of answers) {
    const options = actions(g)
    const action = options.find(typeof answer === 'function' ? answer : a =>
      a.mode === answer || a.id === answer || a.answer === answer || a.server === answer) ??
      branches(g).answers.get(typeof answer === 'number' ? '#' + answer : String(answer))
    if (!action) throw Error('Missing ' + answer + ' at ' + g.decisionState().choice.choose + ' among ' +
      options.slice(0, 12).map(a => [a.label, a.kind, a.mode, a.server].join('/')).join(', '))
    move(g, action)
  }
  return g
}
const root = (g: Match, id: string) => g.installed('corp').find(p => p.id === id)!

type Effect = (g: Match) => number
const hq: Effect = g => g.corp.hand.length
const bank: Effect = g => g.corp.credits
const publicity: Effect = g => g.corp.badPub
const grip: Effect = g => g.runner.hand.length
const tags: Effect = g => g.runner.tags
const installed: Effect = g => g.rig.length
const scored: Effect = g => g.corp.scored.length

function active(id: string, setup: Partial<Puzzle> = {}) {
  const g = table('corp', {
    ...setup, corp: { ...corp, scored: [] },
    servers: [
      ...setup.servers ?? [{ id: 'hq', ice: ['ice_wall', 'fire_wall'] }],
      { id: 'remote4', root: [{ id, counters: { advancement: cards[id].advancement! + 1 } }] },
    ],
  })
  return choose(g, a => a.kind === 'score' && a.id === id, a => a.card === g.corp.scored[0].uid)
}

// Continue through unopposed windows. Keep printed and access choices explicit.
function proceed(g: Match) {
  for (let n = 0; n < 30; n++) {
    if (g.winner || g.decisionState().choice.card) return g
    const pass = actions(g).find(a => a.kind === 'continue')
    if (!pass) return g
    move(g, pass)
  }
  throw Error('No next decision')
}
function run(g: Match, site: string) {
  return proceed(choose(g, a => a.kind === 'run' && a.server === site))
}
function access(id: string, scored: string[] = []) {
  return run(table('runner', {
    corp: { ...corp, scored, deck: [id, ...corp.deck!] },
    servers: [{ id: 'hq', ice: ['ice_wall', 'fire_wall'] }],
    rig: [...rig, 'mimic'],
  }), 'rd')
}
const steal = (g: Match) => choose(g, a => a.access === 'steal')

function observer(id: string, setup: Partial<Puzzle> = {}) {
  return table('runner', {
    corp: { ...corp, scored: [id] },
    servers: [{ id: 'hq', ice: [
      { id: 'ice_wall', counters: { advancement: 1 } }, 'fire_wall',
    ] }, { id: 'remote1', root: [{ id: 'pad_campaign', rezzed: true }] }],
    ...setup,
  })
}

function endTurn(g: Match) {
  const side = g.active
  while (g[side].clicks && g.active === side) proceed(choose(g, a => a.kind === 'credit'))
  const end = actions(g).find(a => a.kind === 'end-turn')
  if (end) move(g, end)
  return proceed(g)
}

function until(g: Match, match: (a: Action) => boolean) {
  for (let n = 0; n < 25; n++) {
    if (actions(g).some(match)) return choose(g, match)
    choose(g, a => a.kind === 'continue')
  }
  throw Error('Missing run opportunity')
}
function duringRun(id: string) {
  const g = observer(id, {
    servers: [{ id: 'rd', ice: ['ice_wall', 'neural_katana'] }],
    corp: { ...corp, scored: [id], hand: ['enigma', 'fire_wall'] },
    runner: { ...runner, hand: Array(6).fill('sure_gamble') },
  })
  g.corp.scored[0].counters[id === 'labyrinthine_servers' ? 'power' : 'agenda'] = 1
  g.apply('corp', 'stop/initiation/always')
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  if (id !== 'labyrinthine_servers') until(g, a => a.card === g.corp.scored[0].uid)
  return g
}

const runnerCredits: Effect = g => g.runner.credits

export type { Effect }
export { corp, runner, rig, table, score, choose, root, hq, bank, publicity, grip, tags, installed, scored, active, proceed, run, access, steal, observer, endTurn, until, duringRun, runnerCredits }
