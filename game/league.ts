/** Offline self-play. Hard gets the opposing starting list in addition to
 * its seat view. Only the label collector and evaluator see hidden cards. */
import { resolve } from 'node:path'
import { observePlayer, startAdaptive, startOpponentTurn } from './ai/adaptive.ts'
import { rival } from './protocol.ts'
import { remoteReview } from './bench/remoteReview.ts'
import { corpReview } from './bench/corpReview.ts'
import { runnerReview } from './bench/runnerReview.ts'
import { planningLists, planReview } from './bench/planReview.ts'
import { Match } from './engine.ts'
import { library as presets } from './lists.ts'
import { accessLists, damageLists } from './bench/damageLists.ts'
import { recoveryLists, scoringLists } from './bench/scoringLists.ts'
import { virusLists } from './bench/virusLists.ts'
import { worlds2026 } from './bench/worlds2026.ts'
import { cards, validate, type Deck } from './catalog.ts'
import { createHash } from 'node:crypto'
import { choose, decide, reviewDecision, type Memory } from './ai.ts'
import { policyRoll } from './policyRoll.ts'
import { choose as guarded } from './bench/guarded.ts'
import { choose as old } from './bench/previous.ts'
import { context } from './ai/context.ts'
import { features, observe, openFeatures, type Observed } from './ai/remoteBelief.ts'
import type { Side, View } from './types.ts'

const recovery = process.env.RECOVERY === 'enriched' ? recoveryLists() : undefined
const worlds = process.env.WORLDS_2026 === '1' ? worlds2026() : undefined
const library = worlds?.decks ?? (recovery
  ? { ...recovery.corps, ...recovery.runners }
  : {
      ...presets,
      ...(process.env.EXTRA_SCORING === '1' ? scoringLists() : {}),
      ...(process.env.EXTRA_VIRUS === '1' ? virusLists() : {}),
      ...(process.env.EXTRA_DAMAGE === '1' ? damageLists() : {}),
      ...(process.env.EXTRA_ACCESS === '1' ? accessLists() : {}),
      ...(process.env.EXTRA_PLANNING === '1' ? planningLists() : {}),
    })
const [mode = 'evaluate', prefix = 'dev', n = '10', ...variants] = process.argv.slice(2)
const collect = mode === 'collect'
// Repeat a deal with independent bot choices without changing deck order.
const aiSalt = process.env.AI_SALT
const repetitions = Number(n)
if (!['evaluate', 'collect'].includes(mode) || !Number.isSafeInteger(repetitions) || repetitions <= 0)
  throw Error('usage: league.ts collect|evaluate seed-prefix repetitions [corp,runner variants ...]')

// Never fit on the held-out lists. Select all decks with SPLIT=all for the
// policy comparison, which includes unfamiliar as well as familiar decks.
const split = process.env.SPLIT || (collect ? 'train' : 'all')
if (!['train', 'test', 'all'].includes(split)) throw Error('unknown split')
const heldOut = worlds?.heldOut ?? new Set([
  'nrdb92328',
  'nrdb99046',
  'blackout',
  'doubleblind',
  'sidechannel',
  'nrdb98898',
  'nrdb92519',
])
function seats(side: Side) {
  return Object.keys(library)
    .sort()
    .filter(
      (k) =>
        library[k].side === side &&
        !['starter', 'boosted'].includes(library[k].format) &&
        (split === 'all' || heldOut.has(k) === (split === 'test')) &&
        (!process.env[side.toUpperCase()] || process.env[side.toUpperCase()]!.split(',').includes(k)),
    )
}
const styles = variants.length
  ? variants
  : collect
  ? ['mix,mix']
  : ['guard,guard', 'new,guard', 'guard,new', 'new,new']
// Compare a frozen Hard pilot on the same perturbed lists and shuffles.
const baseline: typeof choose | undefined = process.env.BASELINE
  ? (await import(resolve(process.env.BASELINE))).choose : undefined
if (styles.some(pair => pair.split(',').some(s => s === 'baseline' || s.startsWith('baseline-'))) && typeof baseline !== 'function')
  throw Error('Set BASELINE to an earlier ai.ts exporting choose')
const shard = Number(process.env.SHARD || 0),
  shards = Number(process.env.SHARDS || 1)
if (!Number.isSafeInteger(shards) || !Number.isSafeInteger(shard) || shard < 0 || shard >= shards)
  throw Error('Expected a shard number from zero through SHARDS - 1')
const corp = seats('corp'),
  runner = seats('runner')
if (!corp.length || !runner.length) throw Error('No opponents selected')
const perturb = process.env.PERTURB
if (perturb && !['1', 'both', 'corp', 'runner'].includes(perturb))
  throw Error('Expected PERTURB=1, both, corp or runner')
type Swap = { side: Side; out: string; in: string; copies: number }
// Each side draws its own replacements, so changing one side or both
// selects the same three playsets for that side. Keep type, agenda points
// and icebreaker status. Economy, breaker subtype and strategy can change.
function unfamiliar(deck: Deck, seed: string, swaps: Swap[]): Deck {
  if (!perturb || (perturb !== '1' && perturb !== 'both' && perturb !== deck.side)) return deck
  const digest = createHash('sha256')
    .update(seed + deck.side)
    .digest()
  let state = digest.readUInt32LE(0) || 1
  const next = () => {
    state ^= state << 13
    state ^= state >>> 17
    state ^= state << 5
    return state >>> 0
  }
  const d = { ...deck, format: 'open', cards: { ...deck.cards } }
  const from = Object.keys(deck.cards)
  const pool = Object.values(cards).filter(
    (c) => !deck.cards[c.id] && c.side === d.side && c.formats.includes('open'),
  )
  let done = 0
  while (from.length && done < 3) {
    const id = from.splice(next() % from.length, 1)[0]
    const source = cards[id],
      qty = d.cards[id]
    const candidates = pool.filter(
      (c) =>
        !d.cards[c.id] &&
        c.type === source.type &&
        c.points === source.points &&
        c.subtypes.includes('icebreaker') === source.subtypes.includes('icebreaker'),
    )
    while (candidates.length) {
      const replacement = candidates.splice(next() % candidates.length, 1)[0]
      d.cards[replacement.id] = qty
      delete d.cards[id]
      if (!validate(d).length) {
        swaps.push({ side: deck.side, out: id, in: replacement.id, copies: qty })
        done++
        break
      }
      delete d.cards[replacement.id]
      d.cards[id] = qty
    }
  }
  if (done !== 3) throw Error('Insufficient legal variants for ' + deck.name)
  return d
}
type OptionalChoice = {
  turn: number; side: Side; focus?: string; prompt?: string; answer: boolean; genericYes: boolean
}

function policy(name: string, i: number, v: View, memory: Memory, opposingDeck: Deck, roll?: number, tier?: number, optional?: OptionalChoice[]) {
  if (tier !== undefined) return (name === 'adaptive' ? choose : baseline!)(v, tier, memory, undefined, true, roll)
  if (name === 'baseline-easy' || name === 'baseline-medium')
    return baseline!(v, name === 'baseline-easy' ? 'easy' : 'medium', memory, undefined, true, roll)
  if (name === 'mix' || name === 'baseline-mix')
    name = ['old', 'guard', name === 'mix' ? 'new' : 'baseline'][i % 3]
  if (name === 'baseline') return baseline!(v, 'hard', memory, opposingDeck.cards, true, roll)
  // Retain public scouting while withholding the list on just this seat.
  if (name === 'closed') return choose(v, 'hard', memory, undefined, true, roll)
  if (name === 'guard') return guarded(v, 'hard', memory)
  if (name === 'old') return old(v, 'medium', memory)
  if (name === 'safe') {
    memory.disableBluff = true
    name = 'new'
  }
  if (name === 'easy' || name === 'medium') return choose(v, name, memory, undefined, true, roll)
  if (name !== 'new') {
    memory.beliefWeight = Number(name)
    if (!Number.isFinite(memory.beliefWeight)) throw Error('Unknown policy ' + name)
  }
  const selected = decide(v, 'hard', memory, opposingDeck.cards, true, roll)
  if (optional && selected.action.answer !== undefined)
    optional.push({
      turn: v.turn, side: v.side, focus: v.focus?.id, prompt: v.promptMessage?.key,
      answer: selected.action.answer, genericYes: !!selected.genericYes,
    })
  return selected.action.key
}
const isAdaptive = (name: string) => name === 'adaptive' || name === 'baseline-adaptive'
let errors = 0
for (const c of corp)
  for (const r of runner)
    for (let i = shard; i < repetitions; i += shards) {
      const seed = [prefix, c, r, i].join('/')
      const swaps: Swap[] = []
      const leftDeck = unfamiliar(library[c], seed, swaps),
        rightDeck = unfamiliar(library[r], seed, swaps)
      for (const variant of styles) {
        const [left, right] = variant.split(',')
        // Both versions start with fresh skill. Only the played actions of
        // the other seat reach the observer. The pilot receives a tier.
        const adaptive = {
          corp: isAdaptive(left) ? startAdaptive(undefined, 'runner') : undefined,
          runner: isAdaptive(right) ? startAdaptive(undefined, 'corp') : undefined,
        }
        const g = new Match(seed, leftDeck, rightDeck)
        const optional: OptionalChoice[] | undefined = !collect && process.env.OPTIONAL_REVIEW === '1' ? [] : undefined
        const remotes = !collect && process.env.REMOTE_REVIEW === '1' ? remoteReview(rightDeck.cards) : undefined
        const review = !collect && process.env.CORP_REVIEW === '1' ? corpReview() : undefined
        const rig = !collect && process.env.RUNNER_REVIEW === '1' ? runnerReview() : undefined
        const plans = !collect && process.env.PLAN_REVIEW === '1' ? planReview() : undefined
        let mem = { corp: {}, runner: {} } as Record<Side, Memory>
        let seen: Observed = {},
          seenTurn = -1
        let steps = 0,
          turns = 0,
          open = 0,
          disguised = 0,
          advanced = 0,
          unicedScores = 0,
          unicedSteals = 0
        const exposed = new Set<string>()
        let rows: number[][] = []
        let tail: string[] = []
        try {
          while (!g.winner) {
            let v = g.project(g.active)
            if (v.side !== v.decision) v = g.project(v.decision)
            if (++steps > 4000) throw Error('Stalled')
            if (v.side === 'runner' && v.phase === 'action' && !v.run) {
              seen = observe(v, seen)
              if (collect && v.turn !== seenTurn) {
                seenTurn = v.turn
                // Restore previously accessed roots just as the pilot does.
                // The full engine supplies the label only after feature extraction.
                const seat = worlds || process.env.OPEN_LISTS === '1'
                  ? context(v, 'hard', mem.runner, leftDeck.cards) : undefined
                for (const s of (seat?.v ?? v).servers.slice(3)) {
                  if (!s.root.some((f) => !f.id && !mem.runner.checked?.includes(f.uid))) continue
                  if (seat && s.root.some(f => f.id && cards[f.id].type === 'agenda')) continue
                  const x = seat ? openFeatures(seat.v, s, seen, seat.opponent) : features(v, s, seen)
                  const y = +g.servers.find((t) => t.id === s.id)!.root.some((a) => a.card.type === 'agenda')
                  rows.push([y, ...x])
                }
              }
            }
            const pilot = v.side === 'corp' ? left : right
            const opposing = v.side === 'corp' ? rightDeck : leftDeck
            const roll = policyRoll(seed, v, g.decisionNumber, aiSalt)
            if (pilot === 'new' && process.env.JUDGMENT === seed && v.actions.length > 1) {
              const evidence = reviewDecision(v, 'hard', mem[v.side], opposing.cards, true, roll)
              console.error(JSON.stringify({ variant, step: steps, turn: v.turn, side: v.side, ...evidence }))
            }
            const key = policy(
              pilot,
              v.side === 'corp' ? i : Math.floor(i / 3),
              v,
              mem[v.side],
              opposing,
              roll,
              adaptive[v.side]?.tier,
              optional,
            )
            const a = v.actions.find((a) => a.key === key)!
            plans?.action(v, a, g, mem[v.side])
            tail.push(v.phase + ' ' + a.label)
            if (tail.length > 10) tail.shift()
            if (process.env.TRACE === seed) console.error(v.turn, v.side, v.phase, v.prompt ?? '', a.label)
            const observer = adaptive[rival(v.side)]
            if (observer) observePlayer(observer, v, key)
            g.apply(v.side, key)
            const next = adaptive[g.active]
            if (next && g.active !== v.active) startOpponentTurn(next, rival(g.active))
            remotes?.action(v, a, g, mem.corp)
            review?.action(v, a, g)
            rig?.action(v, a, g)
            if (v.active === 'corp' && g.active === 'runner') {
              review?.endTurn(g)
              turns++
              const sites = g.servers.filter(
                (s) => !s.ice.length && s.root.some((t) => t.card.type === 'agenda'),
              )
              if (sites.length) open++
              if (
                sites.length &&
                g.servers
                  .slice(3)
                  .some((s) => !s.ice.length && s.root.some((t) => !t.rezzed && t.card.type === 'asset'))
              )
                disguised++
              for (const s of sites)
                for (const t of s.root)
                  if (t.card.type === 'agenda') {
                    if (t.counters.advancement) advanced++
                    exposed.add(t.uid)
                  }
            }
          }
          // Some scored agendas change handles. Counts are deliberately scoped
          // to those observed in the final score areas with the same handle.
          unicedScores = g.corp.scored.filter((t) => exposed.has(t.uid)).length
          unicedSteals = g.runner.scored.filter((t) => exposed.has(t.uid)).length
          console.log(
            JSON.stringify(
              collect
                ? { c, r, i, seed, aiSalt, variant, rows, split: worlds ? split : undefined }
                : {
                    c,
                    r,
                    i,
                    seed,
                    aiSalt,
                    variant,
                    swaps: swaps.length ? swaps : undefined,
                    winner: g.winner,
                    corpTier: adaptive.corp?.tier, runnerTier: adaptive.runner?.tier,
                    remotes: remotes?.finish(),
                    review: review?.finish(g),
                    runnerReview: rig?.stats,
                    planReview: plans?.stats,
                    optional,
                    steps,
                    turns,
                    open,
                    disguised,
                    advanced,
                    unicedScores,
                    unicedSteals,
                  },
            ),
          )
        } catch (e) {
          console.error(seed, variant, String(e), tail.join(' | '))
          if (++errors >= 12) throw e
        }
      }
    }
if (errors) process.exitCode = 1
