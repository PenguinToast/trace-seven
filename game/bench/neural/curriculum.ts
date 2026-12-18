/** Late-game starts for self-play. Deal positions only. Both policies still
 * choose every move and the normal rules decide the winner. */
import { createHash } from 'node:crypto'
import { cards, deckCopies, fixedList, type Deck } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { registry } from '../../registry.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { matchups } from './decks.ts'

export const stages = ['score', 'advance', 'economy', 'build', 'install', 'steal', 'defend', 'race'] as const
type Stage = typeof stages[number]

/** An alternative to late-game puzzles. Keep the real opening, including both
 * complete decks, and put the Corp a few points closer to victory. Both seats
 * see the new total before making a choice. No move is recommended or forced. */
export function openingHandicap(game: Match, points: number) {
  const current = game.project('corp').corp
  if (!Number.isInteger(points) || points < 1 || points > 6 || current.points + points >= current.goal ||
      game.winner || game.corp.extraPoints || game.project(game.actingSeat).phase !== 'mulligan')
    throw Error('Expected a non-winning handicap on a fresh training deal')
  game.corp.extraPoints = points
  game.corp.points += points
}

// Keep setup draws independent of the engine seed stream and of policy RNG.
function sampler(seed: string) {
  let state = createHash('sha256').update('position/' + seed).digest().readUInt32LE() || 1
  const draw = (n: number) => {
    state ^= state << 13
    state ^= state >>> 17
    state ^= state << 5
    return (state >>> 0) % n
  }
  function shuffle<T>(xs: T[]) {
    for (let n = xs.length; n > 1; n--) {
      const i = draw(n)
      ;[xs[n - 1], xs[i]] = [xs[i], xs[n - 1]]
    }
    return xs
  }
  return { draw, shuffle }
}

// Use printed agenda points from actual copies. Some distributions (e.g.
// only three-pointers) cannot make every starting score.
function scored(pool: string[], needed: number) {
  const hands = new Map<number, string[]>([[0, []]])
  for (const id of pool) {
    if (registry[id].stolenActive) continue
    for (const [total, selected] of [...hands]) {
      const points = total + cards[id].points!
      if (points >= 7 || hands.has(points)) continue
      const hand = [...selected, id]
      if (points >= needed) {
        for (const key of hand) pool.splice(pool.indexOf(key), 1)
        return hand
      }
      hands.set(points, hand)
    }
  }
}

type Equipment = { guard: string; breaker: string }

function setup(corp: Deck, runner: Deck, stage: Stage, random: ReturnType<typeof sampler>, equipment?: Equipment, dry = false) {
  const { draw, shuffle } = random
  const attack = stage === 'steal' || stage === 'defend'
  const inHand = stage === 'install' || stage === 'race'
  const all = shuffle(deckCopies(corp.cards))
  const stock = all.filter(id => cards[id].type !== 'agenda')
  const agendas = all.filter(id => cards[id].type === 'agenda')
  const index = agendas.findIndex(id => {
    const d = registry[id], cost = cards[id].advancement
    if (!cost || d.faceup || d.beforeScore || d.requirement || d.scoreRestriction ||
        d.canSteal || d.stealFee || d.stolenActive) return false
    if (equipment && (cost < 2 || d.steal || !cards[id].points)) return false
    if (stage === 'install') return cost === 2
    return stage !== 'race' || (cost >= 3 && cost <= 5)
  })
  if (index === -1) return
  const [prize] = agendas.splice(index, 1)
  const need = 7 - cards[prize].points!
  const corpScored = scored(agendas, need), runnerScored = scored(agendas, need)
  if (!corpScored || !runnerScored) return
  const take = (filter: (id: string) => boolean) => {
    const i = stock.findIndex(filter)
    if (i !== -1) return stock.splice(i, 1)[0]
  }
  const guard = equipment ? take(id => id === equipment.guard) : stage === 'defend' || stage === 'race'
    ? take(id => cards[id].type === 'ice' && (cards[id].cost ?? Infinity) <= 5 &&
      /\[subroutine\] End the run\./i.test(cards[id].text))
    : undefined
  if (stage === 'defend' && !guard) return
  const gap = stage === 'score' ? 0 : stage === 'build' ? 2 : 1
  const advance = cards[prize].advancement! - gap
  const clicks = stage === 'economy' || stage === 'build' ? 2 : inHand ? 3 : 1
  const bank = stage === 'economy' ? 0 : (guard ? cards[guard].cost! : 0) + 2 + draw(4)
  const servers: NonNullable<Puzzle['servers']> = []
  if (!inHand || guard) servers.push({
    id: 'remote1', ice: guard ? [{ id: guard, rezzed: false }] : [],
    root: inHand ? [] : [{ id: prize, counters: { advancement: advance } }],
  })

  // The unclaimed agendas stay in play. Distribute them between HQ and
  // R&D instead of making a free run on Archives the automatic best play.
  const hq = inHand ? [prize] : []
  if (!dry && agendas.length && draw(2)) hq.push(agendas.pop()!)
  hq.push(...stock.splice(0, 1 + draw(3)))
  const rd = shuffle([...agendas, ...stock.splice(0, (stage === 'race' ? 4 : 1) + draw(3))])
  // Only for the separate exploration experiment. Keep every agenda,
  // shuffle the tail and leave HQ and the first five single accesses dry.
  if (dry) {
    if (stock.length < 5) return
    rd.unshift(...stock.splice(0, 5))
  }
  const stack = shuffle(deckCopies(runner.cards))
  if (equipment) {
    const i = stack.indexOf(equipment.breaker)
    if (i < 0) throw Error('Missing registered breaker')
    stack.splice(i, 1)
  }
  const grip = stack.splice(0, 2 + draw(equipment ? 3 : 4))
  if (equipment) grip.splice(draw(grip.length + 1), 0, equipment.breaker)
  const side = attack ? 'runner' : 'corp'
  const position: Puzzle = {
    id: 'practice', title: '@Practice', art: '', side, difficulty: 1, clicks,
    insight: '', hints: ['', ''], target: { kind: 'points' }, servers,
    corp: {
      identity: corp.identity, credits: bank, scored: corpScored, hand: shuffle(hq), deck: rd,
      discard: stock.map(id => draw(3) ? id : { id, faceup: false }),
    },
    runner: {
      identity: runner.identity, credits: 1 + draw(6), hand: grip, scored: runnerScored,
      deck: stack.splice(0, 4 + draw(8)), discard: stack,
    },
  }
  return position
}

function start(deal: string, corp: Deck, runner: Deck, position: Puzzle, turn: number,
  manual: boolean, headless: boolean) {
  const timing = manual ? { corp: { manualWindows: true }, runner: { manualWindows: true } } : undefined
  // AnalysisPosition uses puzzle placement but has no solver, solution,
  // scripted replies, or substituted win conditions.
  return new Match(deal, corp, runner, undefined, {
    position, restore(g) {
      g.turn = turn
      g.serial = 2 * turn - Number(position.side === 'corp')
    },
  }, false, corp.format, timing, headless ? 'headless' : 'full')
}

export function curriculum(deal: string, index: number, pool: 'standard' | 'varied', manual = false, headless = false) {
  if (!['standard', 'varied'].includes(pool) || !Number.isSafeInteger(index) || index < 0)
    throw Error('Expected a training pool and nonnegative curriculum index')
  const stage = stages[index % stages.length]
  const random = sampler(deal)
  const pairs = matchups(pool, Math.floor(index / stages.length))
  for (const [corp, runner] of random.shuffle(pairs)) {
    if (fixedList(corp.format) || corp.identity === 'melies_u_only_the_brightest') continue
    const position = setup(corp, runner, stage, random)
    if (!position) continue
    const game = start(deal, corp, runner, position, 15 + random.draw(8), manual, headless)
    return { game, corp, runner, stage }
  }
  throw Error('No compatible training position for ' + stage)
}

/** Matched diagnostics and isolated exploration. Outside the usual exercise rotation.
 * One unconditional stop, no on-encounter cost. Palisade is strength 4 here.
 * Each listed breaker can pay for the entire encounter on five credits or less. */
const equipment: Equipment[] = [
  ...['palisade', 'ping'].flatMap(guard => ['marjanah', 'cleaver', 'makler'].map(breaker => ({ guard, breaker }))),
  ...['buzzsaw', 'cats_cradle'].map(breaker => ({ guard: 'flyswatter', breaker })),
]

// In these exercises the only ice has one unconditional stop. Quote the
// ordinary break on a separate deal with both sides passing paid windows.
// No action or memory from this price check enters the played position.
function price(game: Match, breaker: string) {
  const bank = game.runner.credits
  for (let step = 0; step < 32 && !game.winner; step++) {
    const v = game.project(game.actingSeat)
    const full = v.actions.find(a => a.id === breaker && a.dynamic === 'auto-pump-and-break')
    if (full) {
      if (v.side !== 'runner' || v.run?.server !== 'remote1' || v.runner.credits !== bank ||
          v.run.credits || v.corp.badPub || !full.creditCost || full.creditCost < 1 ||
          full.clickCost || full.counterBoost || full.breakCounter)
        throw Error('Expected one ordinary credit-only break')
      return full.creditCost
    }
    const next = v.phase === 'action'
      ? v.actions.find(a => a.kind === 'run' && a.server === 'remote1')
      : v.actions.find(a => a.kind === 'continue')
    if (!next || next.creditCost) break
    game.apply(v.side, next.key)
  }
  throw Error('Unable to quote installed breaker')
}

export function breakerLesson(deal: string, index: number, pool: 'standard' | 'varied',
  variant: 'grip' | 'installed' | 'open' | 'committed', manual = false, headless = false, dry = false,
  offset?: number) {
  if (offset !== undefined && (variant !== 'installed' || dry || ![-1, 0, 1].includes(offset)))
    throw Error('Expected an installed breaker diagnostic with a one-credit offset or exact funding')
  if (!['standard', 'varied'].includes(pool) || !Number.isSafeInteger(index) || index < 0 ||
      !['grip', 'installed', 'open', 'committed'].includes(variant))
    throw Error('Expected a training pool, nonnegative index and valid breaker variant')
  const random = sampler(deal)
  for (const [corp, runner] of random.shuffle(matchups(pool, index))) {
    if (fixedList(corp.format) || corp.identity === 'melies_u_only_the_brightest' ||
        corp.identity === 'thule_subsea_safety_below') continue
    const pair = random.shuffle(equipment.filter(p => corp.cards[p.guard] && runner.cards[p.breaker]))[0]
    if (!pair) continue
    const position = setup(corp, runner, 'defend', random, pair, dry)
    if (!position) continue
    const { guard, breaker } = pair
    const turn = 15 + random.draw(8)
    position.clicks = 3
    position.runner.credits = 9 + random.draw(3)
    // The four starts share all other cards, resources and random streams.
    position.servers![0].ice = variant === 'open' ? [] : [{ id: guard, rezzed: true }]
    if (variant === 'open') position.corp.hand!.push(guard)
    if (variant === 'installed' || variant === 'committed') {
      const grip = position.runner.hand!
      grip.splice(grip.indexOf(breaker), 1)
      position.rig = [breaker]
      position.runner.credits -= cards[breaker].cost!
      position.clicks--
    }
    let required: number | undefined
    if (offset !== undefined) {
      required = price(start(deal, corp, runner, structuredClone(position), turn, manual, true), breaker)
      position.runner.credits = required + offset
    }
    const game = start(deal, corp, runner, position, turn, manual, headless)
    if (variant === 'committed' || offset !== undefined) {
      // Start every price arm at the same first Runner action. Otherwise a
      // pre-action response (e.g. False Lead) can take away both clicks.
      // The policy still controls all responses from the first action on.
      for (let step = 0; step < 6; step++) {
        const v = game.project(game.actingSeat)
        if (v.side === 'runner' && v.phase === 'action') break
        const pass = v.actions.find(a => a.kind === 'continue')
        if (!pass) throw Error('Cannot pass before run at ' + deal + ' in ' + v.phase)
        game.apply(v.side, pass.key)
      }
      const run = game.project('runner').actions.find(a => a.kind === 'run' && a.server === 'remote1')
      if (game.actingSeat !== 'runner' || !run) throw Error('Expected a legal basic run on the protected remote')
      if (variant === 'committed') game.apply('runner', run.key)
    }
    return { game, corp, runner, stage: 'breaker' as const, guard, breaker, required }
  }
  throw Error('No compatible training position for breaker')
}
