// Small positions drive the native engine through the same effects and decision windows as a match.
import assert from 'node:assert/strict'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { Match } from '../../engine.ts'
import { cards, decks, type Card } from '../../catalog.ts'
import { registry } from '../../registry.ts'
import type { Definition, Piece, Decision, Flow, Run } from '../../engine/api.ts'

export type Answer = (d: Decision) => number
export const label = (d: Decision, re: RegExp) => d.options.findIndex((o) => re.test(o.label))
export function next(d: Decision) {
  const pass = d.options.findIndex((o) => o.kind === 'continue')
  return pass >= 0 ? pass : /Trash an existing/.test(d.prompt ?? '') ? label(d, /^Decline$/) : 0
}
export function play<T>(flow: Flow<T>, answer: Answer = next): T {
  let step = flow.next(),
    n = 0
  while (!step.done) {
    const d = step.value
    assert.ok(++n < 150, 'Stalled at ' + d.prompt)
    const i = answer(d)
    assert.ok(d.options[i], d.prompt + ' · ' + d.options.map((o) => o.label).join(', '))
    step = flow.next(i)
  }
  return step.value
}
let uid = 0
export function add(g: Match, id: string, zone: 'hand' | 'deck' | 'discard' = 'hand') {
  const card = cards[id]
  const p: Piece = {
    id,
    card,
    uid: 'test' + ++uid,
    zone,
    counters: {},
    marks: {},
    owner: card.side,
    installed: -1,
    rezzed: false,
    faceup: false,
  }
  g[p.owner][zone].unshift(p)
  return p
}
export function fixture(corp?: string, runner?: string) {
  const m = new Match('rig-rulings', decks['starter-corp'], decks['starter-runner'])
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
// Fixtures for effects of cards absent from the NSG pool. No production data is changed.
export function mock(base: string, def: Definition, changes: Partial<Card> = {}) {
  const id = 'fixture' + ++uid
  registry[id] = def
  cards[id] = { ...cards[base], ...changes, id }
  return id
}
export function run(g: Match, ice?: Piece, server = 'hq'): Run {
  return (g.run = {
    ice,
    server: ice?.server ?? server,
    phase: 'approach-ice',
    position: 1,
    credits: 0,
    extra: 0,
    flags: {},
    boosts: {},
    successful: false,
    ended: false,
    accessed: 0,
    stolen: 0,
    subs: ice ? g.subs(ice).map(s => new EncounterRow(s)) : [],
  })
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
