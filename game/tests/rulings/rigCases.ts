// Small positions drive the native engine through the same effects and decision windows as a match.
import assert from 'node:assert/strict'
import { after } from 'node:test'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { Match } from '../../engine.ts'
import { cards, decks, type Card } from '../../catalog.ts'
import { add, exercise } from './corpRulingsHelpers.ts'
import { createRun } from '../../engine/state.ts'
import { registry } from '../../registry.ts'
import type { Definition, Piece, Decision, Flow, Run } from '../../engine/api.ts'

export type Answer = (d: Decision) => number
export const label = (d: Decision, re: RegExp) => d.options.findIndex((o) => re.test(o.label))
export function next(d: Decision) {
  const pass = d.options.findIndex((o) => o.kind === 'continue')
  return pass >= 0 ? pass : /Trash an existing/.test(d.prompt ?? '') ? label(d, /^Decline$/) : 0
}
export function play<T>(flow: Flow<T>, answer: Answer = next): T {
  return exercise(flow, answer)
}
export { add }
let uid = 0
export function fixture(corp?: string, runner?: string, spectators = false) {
  const m = new Match('rig-rulings', decks['starter-corp'], decks['starter-runner'], undefined, undefined, spectators)
  m.turn = 1
  m.serial = 2
  m.active = 'runner'
  for (const side of ['corp', 'runner'] as const) {
    const pl = m[side],
      id = side === 'corp' ? corp : runner
    if (id) Object.assign(pl.identity, { id, card: cards[id] })
    pl.credits = 30
    pl.clicks = 4
    pl.hand = []
    pl.deck = []
    for (let i = 0; i < 8; i++) add(m, side === 'corp' ? 'hedge_fund' : 'sure_gamble', 'deck')
  }
  return m
}
export function put(g: Match, id: string, server?: string, answer: Answer = next) {
  const p = add(g, id)
  play(g.install(p, server, Infinity), answer)
  assert.equal(p.zone, 'installed', id)
  return p
}
export function rez(g: Match, id: string, server = 'hq', answer: Answer = next) {
  const p = put(g, id, server)
  play(g.rez(p, Infinity), answer)
  assert.ok(p.rezzed, id)
  return p
}
// Out-of-pool fixtures belong to the current test only.
export function mock(base: string, def: Definition, changes: Partial<Card> = {}) {
  const id = 'fixture' + ++uid
  registry[id] = def
  cards[id] = { ...cards[base], ...changes, id }
  after(() => {
    delete registry[id]
    delete cards[id]
  })
  return id
}
export function run(g: Match, ice?: Piece, server = 'hq'): Run {
  return (g.run = createRun(ice?.server ?? server, {
    ice,
    phase: 'approach-ice',
    position: 1,
    subs: ice ? g.subs(ice).map(s => new EncounterRow(s)) : [],
  }))
}
export const options = (g: Match, p: Piece, phase = 'action', side = p.owner) =>
  registry[p.id].abilities?.(g, p, side, phase) ?? []
export const use = (g: Match, p: Piece, phase = 'action', answer: Answer = next, i = 0) =>
  play(options(g, p, phase)[i].exec!(), answer)
export const fire = (g: Match, p: Piece, i = 0, answer: Answer = next) =>
  play(g.subs(p)[i].effect(g, p), answer)
export const dynamic = (d: Decision) => {
  const i = d.options.findIndex((o) => o.kind === 'dynamic-ability')
  return i >= 0 ? i : next(d)
}
