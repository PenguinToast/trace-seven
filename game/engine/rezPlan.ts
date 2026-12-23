import { registry, type Piece } from './api.ts'
import type { Match } from './match.ts'
import type { Message } from './messages.ts'

// A hypothetical shortfall does not apply timing or declaration locks.
export function assessRez(g: Match, p: Piece, discount: number, quote: number, surcharge: number, hint: boolean) {
  const ice = p.card.type === 'ice', run = g.run
  const random = !hint && !ice && !g.corp.hand.length && discount !== Infinity && !!g.mod('randomRezTrash', p)
  const outer = !hint && ice && !!run && !!g.flags.blockOuterIce && g.servers.find(t => t.id === p.server)?.ice.at(-1) === p
  const blocked = !hint && (ice ? !!run && !!g.mod('noRezIce', p) : !!g.mod('noRezRoot'))
  const d = g.abilitiesOf(p)
  const printed: Message | undefined = hint ? undefined : d.rezRestriction?.(g, p, discount)
  const exchange = d.rezDiscount?.(g, p) ?? 0
  const available = g.money('corp', 'rez', p)
  const remaining = run?.iceRezzesRemaining ?? -1
  const cost = Math.max(discount === Infinity ? 0 : surcharge, quote - discount - exchange)
  const short = cost - available
  const locked = p.marks.noScoreRez === g.serial || p.marks.noRezThrough >= g.serial || p.marks.lockUntilCorpTurn
  const reason = random ? 'hq' : blocked || outer || ice && remaining === 0 ? 'blocked' :
    locked ? 'locked' : printed ? 'printed' : short > 0 ? 'short' : undefined
  return { cost, short, reason, printed }
}

// An exchange can change the cost. An in-kind payment can leave the
// target uninstalled or empty HQ. Read the live facts on each resumption.
export function payRez(g: Match, p: Piece, stage: 'quote' | 'credits' | 'kind', cost: number, additional: boolean,
  random: boolean, surcharge = 0, free = false) {
  const available = stage === 'quote' ? g.money('corp', 'rez', p) : 0
  const ice = p.card.type === 'ice'
  if (stage === 'quote') {
    if (free) surcharge = 0
    cost += surcharge
    random = !ice && !free && random
    const step = cost < 0 || cost > available ? 'stop' : additional && !free ? 'choose' : 'fund'
    return { step, cost, random, surcharge }
  }
  const step = stage === 'credits' && additional ? 'pay'
    : stage === 'kind' && (p.zone !== 'installed' || p.rezzed) ? 'stop'
    : random ? g.corp.hand.length ? 'trash' : 'stop' : 'reveal'
  return { step, cost, random, surcharge }
}

// The approach forecast uses the same allowance without publishing
// marks on a card. The caller records them after heist effects.
export function iceRez(g: Match, preview: boolean) {
  const track = !preview && (g.deckIncludes('runner', d => !!d.tracksRezTurn) || g.rig.some(t => registry[t.id].tracksRezTurn))
  const order = !preview && !!(registry[g.corp.identity.id].tracksFirstIceRez || registry[g.runner.identity.id].tracksFirstIceRez)
  g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
  if (g.run?.iceRezzesRemaining) g.run.iceRezzesRemaining--
  return { turn: track ? g.serial : -1, order: order ? g.flags.iceRezzed : 0 }
}
