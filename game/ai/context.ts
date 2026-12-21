import { knownCards } from './revealed.ts'
import { scout, type OpponentList } from './opponent.ts'
import { corpStrategy } from './corp/strategy.ts'
import { levels } from '../protocol.ts'
import { priorityPhase } from '../engine/timing.ts'
import type { Face, Server, View } from '../types.ts'
import { runnerStyle } from './decks.ts'
import { activeBreakers } from './encounters.ts'
import type { Memory, Difficulty } from './memory.ts'
import { features, openProbability, probability } from './remoteBelief.ts'

export function indexFaces(v: View) {
  const faces = new Map<string, Face>()
  function register(c: Face) {
    faces.set(c.uid, c)
    c.hosted?.forEach(register)
  }
  for (const p of [v.runner, v.corp]) {
    register(p.identity)
    p.hand.forEach(register)
    p.scored.forEach(register)
    p.discard.forEach(register)
    p.other.forEach(register)
  }
  v.rig.forEach(register)
  for (const s of v.servers) {
    s.root.forEach(register)
    s.ice.forEach(register)
  }
  if (v.run?.temporaryIce) register(v.run.temporaryIce)
  if (v.focus && !faces.has(v.focus.uid)) register(v.focus)
  return faces
}

// Build lookups only when needed. Hypothetical plays can vary the rig,
// hand and budget, but share reads of the original seat's observation.
export function context(v: View, difficulty: Difficulty | number, m: Readonly<Memory>, opponentList?: OpponentList, practice = !!opponentList) {
  // When Smart already stopped for priority, score those plays at their
  // actual timing. Answer the card separately once both players pass.
  if (!m.legacyPriority && v.earlyChoice && v.phase === 'choice' && v.window && v.pause)
    v = { ...v, phase: priorityPhase(v.window), focus: undefined, actions: v.actions.filter(a => !a.earlyAnswer) }
  // Empty Archives can resolve between decisions. Jeitinho tracks all
  // successful centrals this turn, including runs that replaced the breach.
  const successes = v.heist?.centralRuns
  if (successes?.length) {
    const reached = { ...m.reached }, runs = { ...m.runs }
    for (const id of successes) {
      reached[id] = true
      runs[id] ??= 1
    }
    m = { ...m, success: true, reached, runs }
  }
  const tier = typeof difficulty === 'number' ? difficulty : levels.indexOf(difficulty)
  // Half steps alternate planning depth for complete bot turns. Reactions
  // during the following human turn belong to the same plan. The engine
  // increments the round when the Corp starts, before the Runner's turn.
  const turn = v.turn - Number(v.side === 'runner' && v.active === 'corp')
  const depth = turn % 2 ? Math.floor(tier) : Math.ceil(tier)
  // Hints and the skill observer also rank seat views. They do not
  // inherit the practice bot's planning or its opponent list.
  const skirmish = practice && !v.mission && !v.heist
  const list = skirmish && tier === 2 ? opponentList : undefined
  // A root keeps its opaque handle while installed. The Hard Runner
  // can recognize a card from the seat view even without a past access.
  // Knowing its identity doesn't rez it or turn it faceup.
  if (v.side === 'runner' && (list || m.knownRoots)) {
    const name = (f: Face) => (list && f.seenId) ?? m.knownRoots?.[f.uid]
    const seen = (f: Face) => !f.id && !!name(f)
    if (v.servers.some(s => s.root.some(seen)))
      v = { ...v, servers: v.servers.map(s => !s.root.some(seen) ? s : {
        ...s, root: s.root.map(f => seen(f) ? { ...f, id: name(f), facedown: true } : f),
      }) }
  }
  const revealed = list ? knownCards(v, m) : undefined
  const opponent = depth === 2 ? scout(v, m.shown, list, revealed?.hand) : undefined
  const rd = revealed?.top
  let faces: Map<string, Face> | undefined
  let style: ReturnType<typeof runnerStyle> | undefined
  let estimates: Map<string, number> | undefined
  return {
    // Leave the registered list and physical projection intact. Only
    // the pilot's working inventory counts cards created during setup.
    v: v.side === 'runner' && m.startingCards ? { ...v, startingCards: m.startingCards } : v,
    m,
    opponent,
    skirmish,
    rd,
    strategy: corpStrategy(v, depth, opponent, m.corpStyle, skirmish && tier >= 0, rd),
    easy: depth <= 0,
    hard: depth === 2,
    intro: Math.max(0, -tier),
    face: (uid?: string) => (uid ? (faces ??= indexFaces(v)).get(uid) : undefined),
    breakers: activeBreakers(v),
    runnerStyle: () => (style ??= runnerStyle(v)),
    roots: v.servers.flatMap((s) => s.root),
    server: (key?: string) => (key ? v.servers.find((s) => s.id === key) : undefined),
    agendaProbability(s: Server) {
      const known = estimates?.get(s.id)
      if (known !== undefined) return known
      const estimate = opponent?.list ? openProbability(v, s, m.seen, opponent) : probability(features(v, s, m.seen))
      estimates ??= new Map()
      estimates.set(s.id, estimate)
      return estimate
    },
  }
}
export type Context = ReturnType<typeof context> & {
  /** One hypothetical visit after the Corp's last opportunity to rez upgrades. */
  rootRezzesResolved?: string
  turnSetup?: {
    basic?: boolean; futureMenu?: boolean; installed?: boolean; programTrashed?: boolean; taken?: 'ordinary' | 'archives'
    /** The Corp chose a hidden discard. These known copies lie in HQ or Archives. */
    displacedHQ?: readonly string[]
  }
  /** Cards drawn in hypothetical steps since the last seat observation. */
  projectedDraws?: number
  installBoost?: Record<string, number>
  /** Run-start choice, bound before sampling hidden layers. Live faces already include it. */
  runBoost?: { breaker: Face; amount: number } | null
}
