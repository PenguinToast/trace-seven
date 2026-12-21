import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { findPuzzle } from '../../puzzles/index.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle, Slot } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'
import { actions, branches, move } from './driver.ts'

type Scenario = {
  replayPool?: number
  server?: string; rig?: Slot[]; inner?: Slot[]; root?: Slot[]; neighbors?: Puzzle['servers']
  corp?: Partial<Puzzle['corp']>; runner?: Partial<Puzzle['runner']>
}
export const rig = ['corroder', 'crypsis', 'aurora', 'desperado', 'akamatsu_mem_chip', 'daily_casts', 'daily_casts']
export function position(ice: Slot, config: Scenario = {}, active: 'runner' | 'corp' = 'runner') {
  const server = config.server ?? 'hq'
  const base = findPuzzle('pressure-test')!
  const p: Puzzle = {
    ...base, active, turns: 2, clicks: active === 'corp' ? 3 : 4, target: { kind: 'points' },
    rig: config.rig ?? rig,
    servers: [{ id: server, ice: [...config.inner ?? [], ice], root: config.root }, ...config.neighbors ?? []],
    corp: {
      ...base.corp, identity: 'weyland_consortium_building_a_better_world', credits: 16,
      hand: ['ice_wall', 'pad_campaign', 'hedge_fund', 'project_atlas'], discard: ['wall_of_static', 'adonis_campaign'],
      ...config.corp
    },
    runner: {
      identity: 'noise_hacker_extraordinaire', credits: 16,
      hand: ['sure_gamble', 'diesel', 'corroder', 'akamatsu_mem_chip', 'daily_casts'],
      deck: ['diesel', 'sure_gamble', 'corroder', 'daily_casts', 'aurora', 'diesel', 'sure_gamble'],
      discard: ['crypsis', 'aurora'], ...config.runner
    },
  }
  const decks = puzzleDecks(p)
  return new Match('ice', decks.corp, decks.runner, undefined, config.replayPool ? {
    ...p, replay: true, solutionPool: config.replayPool, solutionVersion: 10,
  } : p)
}

export function attack(ice: Slot, config: Scenario = {}) {
  const g = position(ice, config), server = config.server ?? 'hq'
  if (g.actingSeat === 'corp') move(g, a => a.kind === 'continue')
  if (typeof ice === 'object' && ice.rezzed === false) g.apply('corp', 'stop/approach-ice/always')
  return move(g, a => a.kind === 'run' && a.server === server)
}

// Pass the paid window unless the scenario is testing a paid ability.
// End at movement so checks stay inside the attacked layer.
function proceed(g: Match) {
  while (g.run && g.run.phase !== 'movement' && actions(g).some(a => a.kind === 'continue'))
    move(g, a => a.kind === 'continue')
  return g
}

type Pick = string | number | ((a: Action) => boolean)
export function choose(g: Match, ...picks: Pick[]) {
  for (const pick of picks) {
    proceed(g)
    const opts = actions(g)
    const a = typeof pick === 'function' ? opts.find(pick)
      : typeof pick === 'number' ? opts.find(a => a.mode === pick)
        : branches(g).answers.get(pick) ?? opts.find(a => a.mode === pick || a.id === pick || a.server === pick)
    assert.ok(a, `${g.run?.ice?.id}: ${g.decisionState().choice.choose}/${pick}: ${opts.map(a => a.label)}`)
    move(g, a)
  }
  return g
}
export function resolve(g: Match, picks: Record<string, Pick> = {}) {
  for (let n = 0; n < 32; n++) {
    proceed(g)
    if (!g.run || g.run.phase === 'movement') return g
    const key = g.decisionState().choice.choose
    const answer = picks[key]
    if (answer !== undefined) choose(g, answer)
    else move(g, actions(g)[0])
  }
  throw Error('Encounter did not finish')
}

export interface Outcome {
  end?: boolean; credits?: number; corp?: number; tags?: number; hand?: number
  hq?: number; stack?: number; core?: number; click?: number; trash?: string
}

export const site = (g: Match, id = 'hq') => g.servers.find(s => s.id === id)!
export function rez(id: string, config: Scenario = {}) {
  const g = attack({ id, rezzed: false }, config)
  while (g.actingSeat !== 'corp') move(g, a => a.kind === 'continue')
  return move(g, a => a.kind === 'rez' && a.id === id)
}

export const infested = (id: string) => ({ id, rezzed: true, hosted: [{ id: 'botulus', counters: { virus: 1 } }] })
export function breakFirst(g: Match) {
  const target = g.run!.ice!
  move(g, a => a.id === 'botulus', { breakPlan: { ice: target.uid, subs: [0] } })
}

export function until(g: Match, key: string) {
  for (let i = 0; i < 12; i++) {
    if (g.decisionState().choice.choose === key) return
    move(g, a => a.kind === 'continue' || a.kind === 'trigger')
  }
  throw Error('Did not reach ' + key)
}
