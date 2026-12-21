import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { cards, decks } from '../../catalog.ts'
import { discardEvents, registry } from '../../registry.ts'
import { Piece, type Decision, type Flow } from '../../engine/api.ts'
import { createRun } from '../../engine/state.ts'
import { positionAt } from '../../engine/effects.ts'
import { checkPause } from '../audit/pause.ts'

const fixture = (spectators = false) => new Match('rules', decks['starter-corp'], decks['starter-runner'], undefined, undefined, spectators)
function add(g: Match, id: string, zone: 'hand' | 'deck' | 'discard' = 'hand') {
  const card = cards[id]
  assert.ok(card, id)
  const p = new Piece({
    id,
    card,
    owner: card.side,
    uid: g.uid(),
    installed: -1,
    zone,
    counters: {},
    marks: {},
  })
  g[p.owner][zone].unshift(p)
  return p
}
function exercise<T>(flow: Flow<T>, answer: (d: Decision) => number = () => 0): T {
  let step = flow.next()
  for (let n = 0; !step.done; n++) {
    const d = step.value
    assert.ok(n < 100, 'Stalled at ' + (d.prompt ?? d.phase))
    checkPause(positionAt(d))
    const i = answer(d)
    if (!d.options[i]) assert.fail((d.prompt ?? d.phase) + ' · ' + d.options.map(o => o.label).join(', '))
    step = flow.next(i)
  }
  return step.value
}
export const decline = (d: Decision) => Math.max(0, d.options.findIndex(o => o.label === 'Decline'))
function install(g: Match, id: string, site?: string) {
  const p = add(g, id)
  exercise(g.install(p, site, Infinity), decline)
  return p
}
const activate = (g: Match, p: Piece) => exercise(g.rez(p, Infinity))
const run = (g: Match) => (g.run = createRun('rd', { phase: 'encounter-ice', position: 1 }))
const identity = (g: Match, id: string) => {
  const p = add(g, id)
  g[p.owner].hand.shift()
  g[p.owner].identity = p
  p.zone = 'identity'
  return p
}
export { fixture, add, exercise, install, activate, run, identity }
export function live(g: Match, id: string, site = 'new') {
  const p = install(g, id, site)
  activate(g, p)
  return p
}
export const idx = (d: Decision, k: string | Piece | RegExp) =>
  d.options.findIndex((o) =>
    typeof k === 'string' ? o.label === k : k instanceof RegExp ? k.test(o.label) : o.card === k.uid,
  )
export function pick(d: Decision, ...keys: (string | Piece | RegExp)[]) {
  for (const key of keys) {
    const i = idx(d, key)
    if (i >= 0) return i
  }
  return 0
}
export const pass = (d: Decision) => {
  const decline = d.options.findIndex(o => o.mode === 'decline')
  return decline >= 0 ? decline : pick(d, 'Decline', 'No', /^(Pass priority|Continue|Approach|Leave unrezzed|Resolve remaining)/)
}
export function use(g: Match, p: Piece, select: (d: Decision) => number = pass, index = 0) {
  const opts = registry[p.id].abilities!(g, p, p.owner, 'action')
  assert.ok(opts[index], p.card.title)
  exercise(opts[index].exec!(), select)
}
export function step(g: Match, kind: string, p?: Piece) {
  const v = g.project(g.project('corp').decision)
  const o = v.actions.find((a) => a.kind === kind && (!p || a.card === p.uid))
  assert.ok(o, kind + ' ' + (p?.id || '') + ' / ' + v.actions.map((a) => a.label).join(','))
  g.apply(v.side, o.key)
}
export function start(g: Match) {
  step(g, 'keep')
  step(g, 'keep')
  while (g.project('corp').phase !== 'action') step(g, 'continue')
}
export function agenda(g: Match, id: string, site = 'new') {
  const p = install(g, id, site)
  p.counters.advancement = g.advancement(p)
  return p
}
export function scored(g: Match, id: string, n = 0) {
  const p = add(g, id)
  g.move(p, 'scored')
  p.counters.agenda = n
  return p
}
export function standIn(
  t: import('node:test').TestContext,
  p: Piece,
  definition: import('../../engine/api.ts').Definition,
) {
  // Model only the trigger or modifier from an out-of-pool card necessary
  // to exercise an in-pool ruling. Do not add that card to the catalogue.
  const old = registry[p.id]
  registry[p.id] = definition
  const added = (definition.discardTriggers ?? []).filter((event) => !discardEvents.has(event))
  for (const event of added) discardEvents.add(event)
  t.after(() => {
    for (const event of added) discardEvents.delete(event)
    registry[p.id] = old
  })
}
