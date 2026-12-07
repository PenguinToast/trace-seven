import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { context } from '../../ai/context.ts'
import { scoringDefense } from '../../ai/corp/defense.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

// Compare the Corp's forecast with a real attempt at the same remote.
// Force only the target. Each pilot makes its own rez and encounter choices.
function checkStop(g: ReturnType<typeof fixture>, server: string, rig: Record<string, number>, stop: boolean) {
  const agenda = put(g, 'offworld_office', server)
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.runner.credits = 5
  g.corp.credits = 10
  const list = { sure_gamble: 12, ...rig }
  const x = context(g.project('corp'), 'hard', {}, list)
  const forecast = scoringDefense(x, x.server(server)!, g.corp.credits)
  const memory: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  play(g.makeRun(server), d => {
    const previous = g['current']
    g['current'] = d
    const v = g.project(d.side)
    g['current'] = previous
    if (d.side === 'runner') v.decklist = list
    const key = choose(v, 'hard', memory[d.side], d.side === 'corp' ? list : undefined)
    return v.actions.findIndex(a => a.key === key)
  })
  assert.equal(g.runner.scored.includes(agenda), !stop)
  assert.equal(forecast.stop, stop)
}

test('One Crew can remove the only stop beside an upgrade or a toll, but cannot remove two stops', () => {
  for (const inner of ['the_holo_man', 'tithe', 'flyswatter']) {
    const g = fixture()
    const site = put(g, inner, 'new').server!
    put(g, 'flyswatter', site)
    put(g, 'arruaceiras_crew')
    checkStop(g, site, { arruaceiras_crew: 1 }, inner === 'flyswatter')
  }
})

test('Self-modifying Code can fetch Botulus after a single Palisade rezzes', () => {
  const g = fixture()
  const site = put(g, 'palisade', 'new').server!
  put(g, 'self_modifying_code')
  add(g, 'botulus', 'deck')
  checkStop(g, site, { self_modifying_code: 1, botulus: 1 }, false)
})

test('Malandragem can bypass Ping but needs threat 4 to bypass a remote Palisade', () => {
  for (const [ice, late] of [['ping', false], ['palisade', false], ['palisade', true]] as const) {
    const g = fixture()
    if (late) for (let i = 0; i < 2; i++) play(g.agenda(put(g, 'offworld_office', 'new'), 'corp'))
    const site = put(g, ice, 'new').server!
    put(g, 'malandragem')
    checkStop(g, site, { malandragem: 1 }, ice === 'palisade' && !late)
  }
})

test('Only a fresh Flyswatter rez purges Audrey’s virus counters before the encounter', () => {
  for (const rezzed of [true, false]) {
    const g = fixture()
    const site = (rezzed ? rez : put)(g, 'flyswatter', 'new').server!
    put(g, 'audrey_v2').counters.virus = 2
    checkStop(g, site, { audrey_v2: 1 }, !rezzed)
  }
})
