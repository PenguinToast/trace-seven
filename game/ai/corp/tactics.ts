import { cards } from '../../catalog.ts'
import type { Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { has, isAgenda, left, plan, type Plan, skip, spec } from '../shared.ts'
import { protectedRemotes, recoverable } from './scoring.ts'

export const economy = 'Use this card to get more out of each click.'
export const damage = 'Exploit a window to deal damage before the Runner can recover.'
export const acceleration = 'Keep a way to score without leaving the agenda exposed.'

export const tags = (x: Context) => x.v.runner.tags ?? 0
export const agendasInArchives = (x: Context) => x.v.corp.discard.some(isAgenda)
const tagDamage = (x: Context) => Math.min(3, tags(x))
const canFollow = (x: Context, id: string, credits: number, clicks: number) =>
  has(x.v.corp.hand, id) && credits >= (cards[id].cost ?? 0) && clicks >= 1
export function canFlatlineWithMindscaping(x: Context, paid: boolean) {
  const c = x.v.corp
  return (
    !!tags(x) &&
    (tagDamage(x) > x.v.runner.hand.length ||
      (canFollow(x, 'end_of_the_line', c.credits - (paid ? 0 : 2), c.clicks - (paid ? 0 : 1)) &&
        tagDamage(x) + 4 > x.v.runner.hand.length))
  )
}

// Score the operation once higher-priority agendas and mission objectives
// have had a chance to claim it. No assumed access to the Runner’s hand.
export function playOperation(x: Context, f: Face, installed?: Face): Plan {
  const { v, hard, m } = x
  const { corp: c, runner: r } = v
  const id = f.id!
  const style = m.corpStyle
  const grip = r.hand.length
  const money = c.credits
  switch (id) {
    case 'end_of_the_line':
      if (tags(x) >= 2 && c.clicks >= 2 && money >= 6 && grip < 8 &&
          c.hand.some(t => t.id === id && t.uid !== f.uid))
        return plan(80, 'Spend two tags on two copies of End of the Line before the Runner can draw.')
      return plan(grip < 4 ? 80 : 10, damage)
    case 'mindscaping':
      return canFlatlineWithMindscaping(x, false) ? plan(79, damage) : plan(9, economy)
    case 'measured_response':
      return plan(r.credits < 8 && grip < 4 ? 80 : 12, damage)
    case 'backroom_machinations':
    case 'myoshu':
      return plan(26, 'Score the operation for extra agenda points.')
    case 'ip_enforcement':
      if (hard) return r.scored.some(t => recoverable(x, t))
        ? plan(33, 'Reclaim a stolen agenda and score it this turn.') : skip
      if (c.clicks < 3 || !x.roots.some(t => t.id === 'the_holo_man' && c.credits >= (t.rezzed ? 7 : 9)))
        return skip
      return r.scored.some((t) => (spec(t).points ?? 99) <= Math.min(tags(x), c.credits))
        ? plan(24, 'Take back a stolen agenda.')
        : skip
    case 'oppo_research':
      return plan(c.clicks === 1 ? 19 : -5, 'Give tags at the end of the turn to enable a follow-up.')
    case 'trust_operation':
      if (hard && (v.rig.some(t => spec(t).type === 'resource') ||
          c.discard.some(t => spec(t).type === 'ice' || spec(t).type === 'asset')))
        return plan(12, 'Trash a resource and reuse a card in Archives without paying its rez cost.')
      return skip
    case 'bigger_picture':
      return plan(8, economy)
    case 'distributed_tracing':
      return plan(style?.punish ? 10 : 2, damage)
    case 'hypoxia':
      return plan(grip === 0 ? 80 : 11, damage)
    case 'napd_cordon':
    case 'next_activation_command':
    case 'argus_crackdown':
    case 'sync_rerouting':
      return plan(installed && c.clicks === 1 ? 12 : 0, 'Protect an installed agenda through the Runner turn.')
    case 'top_down_solutions':
    case 'red_level_clearance':
    case 'key_performance_indicators':
      return plan(9.3, economy)
    case 'fully_operational':
      return plan(protectedRemotes(x) ? 9.5 : 4, economy)
    case 'sprint':
      return plan(
        c.deck >= 4 && (c.hand.filter(isAgenda).length >= 2 || !installed) ? 8 : 0,
        'Cycle cards and return extra agendas to R&D.',
      )
    case 'petty_cash':
      return plan(9, economy)
    case 'nanomanagement':
    case 'big_deal':
    case 'shipment_from_vladisibirsk':
      return skip
    case 'seamless_launch':
      return x.roots.some(t => isAgenda(t) && !t.installedThisTurn && left(t) >= 2)
        ? plan(22, 'Two advancements in one click can let you score before another run.')
        : skip
    case 'hedge_fund':
    case 'hansei_review':
    case 'government_subsidy':
    case 'predictive_planogram':
      // Hansei trashes from HQ after the operation leaves it. An empty
      // HQ is fine, but a forced agenda discard invites an Archives steal.
      if (hard && id === 'hansei_review' && c.hand.length > 1 && c.hand.every((t) => t.uid === f.uid || isAgenda(t)))
        return skip
      return plan(money < 12 ? 9 : 4.5, 'Use this operation to fund ice and advancements.')
    case 'retribution':
      return plan(v.rig.length ? 10 : 0, 'Trash a key part of the Runner’s rig while they are tagged.')
    case 'public_trail':
      if (style?.punish && has(c.hand, 'end_of_the_line')) return plan(c.credits >= 7 ? 18 : 3, damage)
      if (hard && !r.tags && c.identity.id === 'nbn_reality_plus') {
        // With a reserve, either outcome hurts. At four credits the
        // identity's first-tag payout can fund an immediate Retribution.
        const followUp = c.clicks >= 2 && has(c.hand, 'retribution') &&
          v.rig.some((t) => ['program', 'hardware'].includes(spec(t)?.type))
        return plan(
          money >= 8 || followUp ? 10 : 0,
          'Force an eight-credit payment or earn a tag and a Reality Plus payout.',
        )
      }
      return plan(
        money > 4 && !r.tags && (has(c.hand, 'retribution') || installed?.id === 'orbital_superiority')
          ? 10
          : 0,
        'A tag can enable a follow-up attack on the Runner or their rig.',
      )
    case 'neurospike':
      return plan(x.m.success ? 18 : -20, 'Use the agenda you just scored to deal net damage.')
    default:
      // It costs two credits and leaves HQ before counting the hand.
      if (id === 'your_digital_life' && c.hand.length < 5) return skip
      if (spec(f).subtypes.includes('transaction'))
        return plan(c.credits < 13 ? 7.8 : 3, economy)
      return skip
  }
}
