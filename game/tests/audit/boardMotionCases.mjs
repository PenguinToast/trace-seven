// Deterministic positions for the local motion preview and browser checks.
// Record consecutive decisions, with the effect starting on the first answer.
// The preview can reopen the same position and submit real signed choices.
import assert from 'node:assert/strict'
import { counters, power, raid, remotes, start, turnStart, virus } from './nativeTable.mjs'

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
const hidden = id => ({ id, faceup: false })
const show = (g, ...choices) => ({ g, choices })

function archives(tools, steal, extra = [], rig = []) {
  const discard = [...extra, 'hedge_fund', tools ? 'seamless_launch' : 'hedge_fund', steal ? 'offworld_office' : 'palisade']
    .map(hidden)
  // Group an old faceup Hedge Fund with a newly turned copy.
  discard.push(tools ? 'hedge_fund' : 'seamless_launch')
  if (tools) rig.push('archives_interface')
  const g = raid('archives', { rig, corp: { discard } })
  return steal && !tools ? show(g, pass, a => a.access === 'steal') : show(g, pass)
}

function score(discount) {
  const g = start({
    side: 'corp', clicks: 1, servers: [
      { id: 'remote1', root: [counters('offworld_office', 'advancement', 2)] },
      { id: 'remote2', root: [counters('offworld_office', 'advancement', 3), ...(discount ? ['sansan_city_grid'] : [])] },
    ],
  })
  const [target, grid] = g.server('remote2').root
  return show(g, grid ? a => a.kind === 'rez' && a.card === grid.uid : a => a.kind === 'advance' && a.card === target.uid)
}

function damage(amount) {
  const g = raid('remote1', {
    rig: [power('airbladex_jsrf_ed', 4)], servers: remotes(['snare']),
    runner: { hand: ['sure_gamble', 'cleaver', 'unity', 'diesel'] },
  })
  g.until(v => v.actions.some(yes))
  answer(g, yes)
  return show(g, mode(amount))
}

function charge() {
  const g = raid('hq', { rig: ['orca', power('airbladex_jsrf_ed', 3)], servers: [{ id: 'hq', ice: ['karuna'] }] })
  answer(g, fullBreak)
  return show(g, pick(g.rig[1]))
}

function transfer() {
  const g = turnStart('runner', { rig: [virus('friday_chip', 2), virus('leech', 1), virus('leech', 1)] })
  return show(g, pick(g.rig[2]))
}

function forced(stop) {
  const g = raid('hq', {
    rig: ['cleaver'], servers: [{ id: 'hq', ice: ['konjin'] }, { id: 'rd', ice: ['palisade'] }],
  })
  answer(g, mode(1))
  answer(g, mode(0))
  return show(g, pick(g.server('rd').ice[0]), stop ? pass : fullBreak)
}

function peek() {
  const g = start({
    corp: { hand: ['offworld_office'], deck: ['hedge_fund', 'seamless_launch', 'palisade'] },
    runner: { hand: ['chrysopoeian_skimming'] },
  })
  g.pick(a => a.kind === 'play')
  return show(g, mode('decline'))
}

function stack() {
  const g = raid('hq', { rig: ['prognostic_q_loop'], runner: { deck: ['sure_gamble', 'wildcat_strike'] } })
  return show(g, yes)
}

const cases = [
  ['archives', 'Archives · Automatic access', () => archives(false, false)],
  ['archives-picks', 'Archives · Quick picks', () => archives(true, true)],
  ['archives-tools', 'Archives · Host and remove', () =>
    archives(true, true, ['cyberdex_virus_suite'], ['cupellation'])],
  ['archives-last', 'Archives · Last card', () => show(raid('archives', {
    rig: ['archives_interface', 'cupellation'], corp: { discard: ['hedge_fund', 'offworld_office'].map(hidden) },
  }), pass)],
  ['archives-large', 'Archives · Eight turned faceup', () =>
    archives(false, false, ['wall_of_static', 'seamless_launch', 'ice_wall', 'enigma', 'ice_wall'])],
  ['archives-steal', 'Archives · Steal an agenda', () => archives(false, true)],
  ['score', 'Score · Last click', () => score(false), 'corp'],
  ['score-drop', 'Score · Lower requirement', () => score(true), 'corp'],
  ['block', 'Snare! · Prevent all 3', () => damage(3)],
  ['partial', 'Snare! · Prevent 2 of 3', () => damage(2)],
  ['charge', 'Charge · Orca to AirbladeX', charge],
  ['transfer', 'Virus · Friday Chip to Leech', transfer],
  ['forced', 'Kōnjin · Resume the run', () => forced(false)],
  ['forced-stop', 'Kōnjin · End the run', () => forced(true)],
  ['peek', 'Private look · R&D', peek],
  ['stack', 'Private look · Stack', stack],
]

export function openScenario(id, index = 0) {
  const scenario = cases.find(([name]) => name === id)
  assert(scenario, 'Unknown motion case')
  const { g, choices } = scenario[2]()
  assert(Number.isInteger(index) && index >= 0 && index <= choices.length)
  for (const choose of choices.slice(0, index)) answer(g, choose)
  return g
}

export const scenarios = cases.map(([id, title, setup, side = 'runner']) => {
  const { g, choices } = setup()
  const seats = () => ({
    corp: g.project('corp'),
    runner: g.project('runner'),
  })
  const frames = [seats()], keys = []
  for (const choose of choices) {
    keys.push(answer(g, choose))
    frames.push(seats())
  }
  return { id, title, side, frames, keys }
})
