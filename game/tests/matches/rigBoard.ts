import assert from 'node:assert/strict'
import type { Action } from '../../types.ts'
import { branches, move } from './driver.ts'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'

type Setup = Partial<Puzzle['runner']> & {
  clicks?: number
  flags?: Puzzle['flags']
  ice?: Slot[]
  sites?: Puzzle['servers']
  corp?: Partial<Puzzle['corp']>
  active?: Puzzle['active']
}
export function table(rig: Slot[], { ice = [], sites = [], flags, corp = {}, active, clicks, ...runner }: Setup = {}) {
  const base = findPuzzle('pressure-test')!
  const p: Puzzle = { ...base, flags, active, clicks: clicks ?? (active ? 1 : 4), turns: 3, rig, servers: [{ id: 'hq', ice }, ...sites],
    corp: { ...base.corp, credits: 12, deck: ['hedge_fund', 'ice_wall', 'beanstalk_royalties'], ...corp },
    runner: { ...base.runner, identity: 'chaos_theory_wunderkind', credits: 24, hand: [], deck: ['sure_gamble', 'diesel', 'dirty_laundry'], ...runner },
  }
  const seats = puzzleDecks(p)
  return new Match('rig', seats.corp, seats.runner, undefined, p)
}

export const answer = (yes: boolean) => (a: Action) => a.answer === yes
export const accesses = (g: Match) => g.project('runner').events!.flatMap(e => e.kind === 'run' && e.access ? [e.access] : [])
export const beginTurn = (rig: Slot[], ice: Slot[] = []) =>
  choose(table(rig, { ice, active: 'corp' }), a => a.kind === 'credit', a => a.kind === 'end-turn')
export const burst = (id: string) => (a: Action) => a.id === id && a.dynamic === 'auto-pump-and-break'
export const card = (id: string) => (a: Action) => a.id === id
export const counters = (id: string, kind: string, n: number) => ({ id, counters: { [kind]: n } })
export const ghost = (n: number) => counters('ghost_runner', 'credit', n)
export const ids = (pile: { id: string }[]) => pile.map(p => p.id)
export const installed = (g: Match, id: string) => g.rig.find(p => p.id === id)!
export const mode = (mode: string | number) => (a: Action) => a.mode === mode
export const proceed = (a: Action) => a.kind === 'continue'
export const run = (server: string) => (a: Action) => a.kind === 'run' && a.server === server
export const hq = run('hq')
export const decline = mode('decline')

export function choose(g: Match, ...picks: ((a: Action) => boolean)[]) {
  for (const pick of picks) move(g, pick)
  return g
}

export function next(g: Match, prompt: string) {
  for (let i = 0; i < 12 && g.decisionState().choice.choose !== prompt; i++) move(g, proceed)
  assert.equal(g.decisionState().choice.choose, prompt)
  return g
}

export function pick(g: Match, category: string) {
  const { rule, answers } = branches(g)
  const selected = answers.get(category)
  assert.ok(selected, rule + ' does not offer ' + category)
  return move(g, selected)
}

export function reachEncounter(g: Match) {
  for (let i = 0; i < 8 && g.run?.phase !== 'encounter-ice'; i++) move(g, proceed)
  assert.equal(g.run?.phase, 'encounter-ice')
}
