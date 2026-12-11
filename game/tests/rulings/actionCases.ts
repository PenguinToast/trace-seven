import test, { after } from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { cards, decks } from '../../catalog.ts'
import { add as create, exercise } from './corpRulingsHelpers.ts'
import { createRun } from '../../engine/state.ts'
import { registry } from '../../registry.ts'
import type { Piece, Flow, Decision, Definition, Run } from '../../engine/api.ts'

const fixture = (side: 'corp' | 'runner' = 'runner') => {
  const g = new Match('expanded', decks['starter-corp'], decks['starter-runner'])
  g.serial = 2
  g.active = side
  g.goal = 20
  g.runner.hand.length = g.corp.hand.length = 0
  g.runner.deck.length = g.corp.deck.length = 0
  g.runner.credits = g.corp.credits = 20
  g.runner.clicks = g.corp.clicks = 3
  return g
}
let uid = 0
type Pick = (d: Decision) => number | undefined
function advance<T>(flow: Flow<T>, pick?: Pick) {
  return exercise(flow, d => pick?.(d) ?? Math.max(0,
    d.options.findIndex(o => o.kind === 'continue' || o.mode === 'decline' || o.label === 'Decline'),
  ))
}
function installed(g: Match, id: string, site?: string) {
  const p = create(g, id)
  advance(g.install(p, site, Infinity))
  if (p.owner === 'corp' && p.card.type !== 'agenda') advance(g.rez(p, Infinity))
  return p
}

function label(d: Decision, text: string) {
  const i = d.options.findIndex((o) => o.label.includes(text))
  return i < 0 ? undefined : i
}
export function chooseAbility(card: Piece, mode?: string): Pick {
  return d => {
    const i = d.options.findIndex(o => o.kind === 'ability' && o.card === card.uid && o.abilityMode === mode)
    return i < 0 ? undefined : i
  }
}
const choose =
  (text: string): Pick =>
  (d) =>
    label(d, text)
function play(g: Match, id: string, pick?: Pick) {
  const p = create(g, id)
  assert.ok(g.canPlay(p), id)
  advance(g.play(p), pick)
  return p
}
function pile(g: Match, id: string, n = 1, zone: 'deck' | 'hand' | 'discard' = 'deck') {
  return Array.from({ length: n }, () => {
    const p = create(g, id, zone === 'deck' ? 'deck' : 'hand')
    if (zone === 'discard') g.move(p, 'discard')
    return p
  })
}
function inRun(g: Match, server = 'hq', more: Partial<Run> = {}): Run {
  return (g.run = createRun(server, { phase: 'movement', ...more }))
}
// A rules-equivalent trigger on a test identity stands in for out-of-pool text.
// The engine never receives an alternate definition of a playable card.
function proxy(g: Match, side: 'runner' | 'corp', d: Definition) {
  const p = g[side].identity
  const id = 'fixture:' + uid++
  registry[id] = d
  after(() => { delete registry[id] })
  p.id = id
}
function use(g: Match, p: Piece, pick?: Pick, index = 0, phase = g.run?.phase ?? 'action') {
  const o = registry[p.id].abilities!(g, p, p.owner, phase)[index]
  assert.ok(o?.exec, p.id + ' · ' + phase)
  advance(o.exec(), pick)
}
export {
  test,
  assert,
  cards,
  registry,
  fixture,
  create,
  advance,
  installed,
  label,
  choose,
  play,
  pile,
  inRun,
  proxy,
  use,
}
type Game = ReturnType<typeof fixture>
export function identity(g: Game, id: string) {
  const p = g[cards[id].side].identity
  p.id = id
  p.card = cards[id]
  return p
}
// Advance a real action phase through the next action menu, preserving reaction windows.
export function act(g: Game, action?: string | Pick, pick?: Pick) {
  if (action) {
    const n = typeof action === 'string' ? label(g['current'], action) : action(g['current'])
    assert.notEqual(n, undefined, typeof action === 'string' ? action : 'Missing action')
    g['next'](n)
  }
  for (let i = 0; g['current'].phase !== 'action'; i++) {
    const d = g['current']
    assert.ok(!g.winner && i < 60)
    g['next'](
      pick?.(d) ??
        Math.max(
          0,
          d.options.findIndex((o) => o.kind === 'continue'),
        ),
    )
  }
}
