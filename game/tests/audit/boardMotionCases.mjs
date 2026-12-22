// Deterministic positions for the local motion preview and browser checks.
// Record consecutive decisions, with the effect starting on the first answer.
// The preview can reopen the same position and submit real signed choices.
import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { fixture, step } from '../rulings/corpRulingsHelpers.ts'
import { add, put, rez } from '../rulings/rigCases.ts'

const pass = a => a.kind === 'continue'
const fullBreak = a => a.dynamic === 'auto-pump-and-break'
const pick = card => a => a.card === card.uid
const mode = value => a => a.mode === value
const yes = a => a.answer === true

function answer(g, choose) {
  const v = g.project(g.actingSeat)
  const action = v.actions.find(choose)
  assert(action, (v.prompt ?? v.phase) + ' · ' + v.actions.map(a => a.label).join(', '))
  g.apply(v.side, action.key)
  return action.key
}
function start(g, server) {
  step(g, 'keep')
  step(g, 'keep')
  if (server && g.project(g.actingSeat).phase === 'start-window') answer(g, pass)
  if (server) answer(g, a => a.kind === 'run' && a.server === server)
}

function archives(g, tools, steal) {
  if (tools) put(g, 'archives_interface')
  for (const id of ['hedge_fund', tools ? 'seamless_launch' : 'hedge_fund', steal ? 'offworld_office' : 'palisade'])
    add(g, id, 'discard')
  // The quick picker groups the old faceup Hedge Fund with a newly turned copy.
  add(g, tools ? 'hedge_fund' : 'seamless_launch', 'discard').faceup = true
  start(g, 'archives')
  return steal && !tools ? [pass, a => a.access === 'steal'] : [pass]
}

function score(g, discount) {
  g.active = 'corp'
  put(g, 'offworld_office', 'new').counters.advancement = 2
  const target = put(g, 'offworld_office', 'new')
  target.counters.advancement = 3
  const grid = discount && put(g, 'sansan_city_grid', target.server)
  start(g)
  while (g.project('corp').phase !== 'action') answer(g, pass)
  step(g, 'credit')
  step(g, 'credit')
  return [grid ? a => a.kind === 'rez' && a.card === grid.uid : a => a.kind === 'advance' && a.card === target.uid]
}

function damage(g, amount) {
  put(g, 'airbladex_jsrf_ed').counters.power = 4
  const snare = put(g, 'snare', 'new')
  start(g, snare.server)
  answer(g, pass)
  answer(g, pass)
  answer(g, yes)
  return [mode(amount)]
}

function charge(g) {
  put(g, 'orca')
  const target = put(g, 'airbladex_jsrf_ed')
  rez(g, 'karuna', 'hq')
  start(g, 'hq')
  answer(g, fullBreak)
  return [pick(target)]
}

function transfer(g) {
  put(g, 'friday_chip').counters.virus = 2
  put(g, 'leech').counters.virus = 1
  const target = put(g, 'leech')
  target.counters.virus = 1
  start(g)
  return [pick(target)]
}

function forced(g, stop) {
  rez(g, 'konjin', 'hq')
  const target = rez(g, 'palisade', 'rd')
  put(g, 'cleaver')
  start(g, 'hq')
  answer(g, mode(1))
  answer(g, mode(0))
  return [pick(target), stop ? pass : fullBreak]
}

function peek(g) {
  const play = add(g, 'chrysopoeian_skimming')
  add(g, 'offworld_office')
  for (const id of ['palisade', 'seamless_launch', 'hedge_fund']) add(g, id, 'deck')
  start(g)
  step(g, 'play', play)
  return [mode('decline')]
}

function stack(g) {
  put(g, 'prognostic_q_loop')
  for (const id of ['wildcat_strike', 'sure_gamble']) add(g, id, 'deck')
  start(g, 'hq')
  return [yes]
}

const cases = [
  ['archives', 'Archives · Automatic access', g => archives(g, false, false)],
  ['archives-picks', 'Archives · Quick picks', g => archives(g, true, true)],
  ['archives-tools', 'Archives · Host and remove', g => {
    put(g, 'cupellation')
    add(g, 'cyberdex_virus_suite', 'discard')
    return archives(g, true, true)
  }],
  ['archives-last', 'Archives · Last card', g => {
    put(g, 'archives_interface')
    put(g, 'cupellation')
    add(g, 'hedge_fund', 'discard')
    add(g, 'offworld_office', 'discard')
    start(g, 'archives')
    return [pass]
  }],
  ['archives-large', 'Archives · Eight turned faceup', g => {
    for (const id of ['wall_of_static', 'seamless_launch', 'ice_wall', 'enigma', 'ice_wall'])
      add(g, id, 'discard')
    return archives(g, false, false)
  }],
  ['archives-steal', 'Archives · Steal an agenda', g => archives(g, false, true)],
  ['score', 'Score · Last click', g => score(g, false), 'corp'],
  ['score-drop', 'Score · Lower requirement', g => score(g, true), 'corp'],
  ['block', 'Snare! · Prevent all 3', g => damage(g, 3)],
  ['partial', 'Snare! · Prevent 2 of 3', g => damage(g, 2)],
  ['charge', 'Charge · Orca to AirbladeX', charge],
  ['transfer', 'Virus · Friday Chip to Leech', transfer],
  ['forced', 'Kōnjin · Resume the run', g => forced(g, false)],
  ['forced-stop', 'Kōnjin · End the run', g => forced(g, true)],
  ['peek', 'Private look · R&D', peek],
  ['stack', 'Private look · Stack', stack],
]

function prepare(setup) {
  const g = fixture()
  g.upgradeMenu('board-motion', 0, 'test')
  g.active = 'runner'
  g.turn = 3
  g.corp.credits = g.runner.credits = 10
  return { g, choices: setup(g) }
}

export function openScenario(id, index = 0) {
  const scenario = cases.find(([name]) => name === id)
  assert(scenario, 'Unknown motion case')
  const { g, choices } = prepare(scenario[2])
  assert(Number.isInteger(index) && index >= 0 && index <= choices.length)
  for (const choose of choices.slice(0, index)) answer(g, choose)
  return g
}

export const scenarios = cases.map(([id, title, setup, side = 'runner']) => {
  const { g, choices } = prepare(setup)
  const seats = () => ({
    corp: privateBoard(g.project('corp'), 'corp'),
    runner: privateBoard(g.project('runner'), 'runner'),
  })
  const frames = [seats()], keys = []
  for (const choose of choices) {
    keys.push(answer(g, choose))
    frames.push(seats())
  }
  return { id, title, side, frames, keys }
})
