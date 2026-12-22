import { registry, type Piece } from './api.ts'
import type { Match } from './match.ts'
import type { Message } from './messages.ts'
import { buffer, decide } from './nativeActions.ts'
import { nativeActions } from './native.ts'

const restrictions = [undefined, 'hq', 'blocked', 'locked', 'printed', 'short'] as const
const stages = { quote: 0, credits: 1, kind: 2 } as const
const steps = ['stop', 'choose', 'fund', 'pay', 'trash', 'reveal'] as const

// Capture all callback results before borrowing the scratch buffer.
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
  if (!nativeActions) {
    const cost = Math.max(discount === Infinity ? 0 : surcharge, quote - discount - exchange)
    const short = cost - available
    const locked = p.marks.noScoreRez === g.serial || p.marks.noRezThrough >= g.serial || p.marks.lockUntilCorpTurn
    const reason = random ? 'hq' : blocked || outer || ice && remaining === 0 ? 'blocked' :
      locked ? 'locked' : printed ? 'printed' : short > 0 ? 'short' : undefined
    return { cost, short, reason, printed }
  }
  const words = buffer(19)
  words[0] = +ice
  words[1] = g.corp.hand.length
  words[2] = +random
  words[3] = +outer
  words[4] = g.flags.blockOuterIce || 0
  words[5] = +blocked
  words[6] = remaining
  words[7] = g.serial
  words[8] = p.marks.noScoreRez ?? -1
  words[9] = p.marks.noRezThrough ?? -1
  words[10] = p.marks.lockUntilCorpTurn || 0
  words[11] = Number(!!printed)
  words[12] = quote
  words[13] = surcharge
  words[14] = discount
  words[15] = exchange
  words[16] = available
  decide('assessRez', words, 19)
  return { cost: words[12], short: words[18], reason: restrictions[words[17]], printed }
}

// An exchange can change the cost. An in-kind payment can leave the
// target uninstalled or empty HQ. Read the live facts on each resumption.
export function payRez(g: Match, p: Piece, stage: keyof typeof stages, cost: number, additional: boolean,
  random: boolean, surcharge = 0, free = false) {
  const available = stage === 'quote' ? g.money('corp', 'rez', p) : 0
  const ice = p.card.type === 'ice'
  if (!nativeActions) {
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
  const words = buffer(12)
  words[0] = stages[stage]
  words[1] = cost
  words[2] = surcharge
  words[3] = +free
  words[4] = available
  words[5] = +ice
  words[6] = +random
  words[7] = +additional
  words[8] = Number(p.zone === 'installed')
  words[9] = Number(!!p.rezzed)
  words[10] = g.corp.hand.length
  decide('payRez', words, 12)
  return { step: steps[words[11]], cost: words[1], random: !!words[6], surcharge: words[2] }
}

// The approach forecast uses the same allowance without publishing
// marks on a card. The caller records them after heist effects.
export function iceRez(g: Match, preview: boolean) {
  const track = !preview && (g.deckIncludes('runner', d => !!d.tracksRezTurn) || g.rig.some(t => registry[t.id].tracksRezTurn))
  const order = !preview && !!(registry[g.corp.identity.id].tracksFirstIceRez || registry[g.runner.identity.id].tracksFirstIceRez)
  if (!nativeActions) {
    g.flags.iceRezzed = (g.flags.iceRezzed || 0) + 1
    if (g.run?.iceRezzesRemaining) g.run.iceRezzesRemaining--
    return { turn: track ? g.serial : -1, order: order ? g.flags.iceRezzed : 0 }
  }
  const words = buffer(5)
  words[0] = g.flags.iceRezzed || 0
  words[1] = g.run?.iceRezzesRemaining ?? -1
  words[2] = g.serial
  words[3] = +track
  words[4] = +order
  decide('iceRez', words, 5)
  g.flags.iceRezzed = words[0]
  if (g.run && words[1] >= 0) g.run.iceRezzesRemaining = words[1]
  return { turn: words[3], order: words[4] }
}
