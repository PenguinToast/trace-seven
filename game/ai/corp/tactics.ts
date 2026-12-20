import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import type { Context } from '../context.ts'
import { historicalOperation } from './historical.ts'
import { flatlineBlocked, historicalMeat, meatBonus, meatShield, operationHit, stolenLastTurn } from '../historicalDamage.ts'
import { traceBoostNeeded } from '../trace.ts'
import { remainingDeck } from '../remaining.ts'
import { has, isAgenda, left, plan, type Plan, responsesCovered, skip, spec, threat } from '../shared.ts'
import { buyTags, clearWindow } from './pressure.ts'
import { scoringDefense } from './defense.ts'
import { clearOne } from './purge.ts'
import { protectedRemotes, recoverable, winsAfterHit } from './scoring.ts'

export const economy = 'Use this card to get more out of each click.'
export const damage = 'Exploit a window to deal damage before the Runner can recover.'
export const acceleration = 'Keep a way to score without leaving the agenda vulnerable.'

export const tags = (x: Context) => x.v.runner.tags ?? 0
export const agendasInArchives = (x: Context) => x.v.corp.discard.some(isAgenda)

// Re-evaluate after every shot. A prevention payment, a damage draw
// or a spent Spire counter can change how many more hits are needed.
export function lethalResponse(x: Context) {
  if (flatlineBlocked(x.v)) return
  const { v } = x, { corp: c, runner: r } = v
  if (!x.opponent?.list || v.active !== 'corp' || !c.clicks) return
  const recovering = v.phase === 'choice' && v.focus?.id === 'the_basalt_spire'
  if (v.phase !== 'action' && !recovering) return
  const id = 'measured_response', hit = cardHints[id]!.successDamage!
  if (threat(v) < hit.threat) return
  const need = responsesCovered(hit, r.hand.length, r.credits) + 1
  const price = cards[id].cost!
  if (need > c.clicks || need * price > c.credits + c.clicks - need) return
  const copies = c.hand.filter(f => f.id === id).length
  const spire = v.actions.find(a => a.kind === 'ability' && a.id === 'the_basalt_spire')
  if (copies + Number(recovering || !!spire) < need || (!copies && !has(c.discard, id))) return
  const play = v.actions.find(a => a.kind === 'play' && a.id === id)
  if (play) return play
  if (!v.lastSuccessfulRun) return
  if (recovering) return v.actions.find(a => a.pickPurpose === 'recover' && a.id === id)
  if (c.credits < price) return v.actions.find(a => a.kind === 'credit')
  if (!copies) return spire
}

export const tagDamage = operationHit

// Search a normal turn of hits in either order. A paid mode prompt has
// already consumed its click and credits. Never spend the same copy twice.
export function lethalTagDamage(x: Context, first: Face, timing: 'now' | 'paid' | 'fund') {
  if (flatlineBlocked(x.v)) return false
  const { corp: c, runner: r } = x.v
  const depth = x.hard && x.strategy.shared ? 3 : 2
  function finish(f: Face, count: number, grip: number, bank: number, clicks: number, used: string[], shield?: number): boolean {
    let hit = tagDamage(f.id!, count)
    if (!hit) return false
    if (used.length || timing !== 'paid') {
      clicks -= spec(f).subtypes.includes('double') ? 2 : 1
      bank -= spec(f).cost ?? 0
    }
    // Only spare clicks can fund the line. Ask for a credit only when needed.
    if (clicks < 0 || bank + (timing === 'fund' ? clicks : 0) < 0) return false
    if (historicalMeat.has(f.id!) || f.id === 'end_of_the_line') {
      hit += meatBonus(x.v)
      shield ??= meatShield(x.v)
      const stopped = Math.min(hit, shield)
      hit -= stopped
      shield -= stopped
    }
    if (hit > grip) return timing !== 'fund' || bank < 0
    if (!clicks || used.length + 1 >= depth) return false
    if (cardHints[f.id!]?.tagDamage?.spendsTag) count--
    return count > 0 && c.hand.some(t => t.uid !== f.uid && !used.includes(t.uid) &&
      finish(t, count, grip - hit, bank, clicks, [...used, f.uid], shield))
  }
  if (finish(first, tags(x), r.hand.length, c.credits, c.clicks, [])) return true
  const raw = tagDamage(first.id!, tags(x))
  const hit = raw && (historicalMeat.has(first.id!) || first.id === 'end_of_the_line')
    ? raw + meatBonus(x.v) - meatShield(x.v) : raw
  return x.hard && x.strategy.shared && timing !== 'fund' && hit > 0 && hit <= r.hand.length &&
    winsAfterHit(x, first, hit, timing === 'paid')
}

// A terminal play has to come last. Use an otherwise low-value click
// when that puts the optional extra tags within reach this turn.
export function fundTags(x: Context) {
  const { corp: c, actions } = x.v
  if (!x.hard || !x.strategy.shared || c.clicks < 2 || threat(x.v) < 3) return false
  return actions.some(a => {
    const offer = a.kind === 'play' && a.id && cardHints[a.id]?.optional
    if (!offer || offer.kind !== 'terminalTags') return false
    const gap = offer.cost - (a.poolAfter ?? c.credits - (a.creditCost ?? cards[a.id!].cost ?? 0))
    return gap > 0 && gap <= c.clicks - (a.clickCost ?? 1) &&
      buyTags(x, tags(x) + offer.base, offer.extra, offer.cost, offer.cost, true)
  })
}

// Count tags we can force. The Runner can sacrifice a companion
// instead of accepting its upkeep tag after a nonlethal hit.
function pressureAfterHit(x: Context, f: Face, hit: number) {
  const { corp: c, runner: r, rig, actions } = x.v
  const bank = c.credits - (spec(f).cost ?? 0)
  const grip = r.hand.length - hit
  if (!x.opponent?.list || grip > 1 || bank < 0) return false
  // Count only an offered tag play we can pay for after this hit.
  let forced = 0, reserve = bank
  for (const a of actions) {
    const tags = a.kind === 'play' && a.id && cardHints[a.id]?.optional
    if (!tags || tags.kind !== 'terminalTags' || c.clicks < 1 + (a.clickCost ?? 1)) continue
    const left = bank - (a.creditCost ?? cards[a.id!].cost ?? 0)
    if (left < 0) continue
    const boost = threat(x.v) >= 3 && left >= tags.cost &&
      buyTags(x, tags.base, tags.extra, left, tags.cost, true, f.uid)
    const count = tags.base + (boost ? tags.extra : 0)
    if (count > forced) {
      forced = count
      reserve = left - (boost ? tags.cost : 0)
    }
  }
  if (forced < 2) return false
  // Estimate automatic refills from the unseen pool. A listed card may
  // already be in the heap. Never inspect individual cards in the grip.
  let refill = 0
  for (const t of rig)
    if (!t.suppressed && !t.facedown) refill += cardHints[t.id!]?.extraBasicDraw ?? 0
  for (const id in x.opponent.list) {
    const draw = cardHints[id]?.drawOnGripTrash
    if (draw) refill += draw * hit * x.opponent.possible(id) / (r.deck + r.hand.length)
  }
  // Two spare clicks next turn can fund a single follow-up. Count the
  // grip it actually threatens, not the size of the hit we just spent.
  let follow = 0
  for (const t of c.hand)
    if (t.uid !== f.uid && (spec(t).cost ?? 0) <= reserve + 2)
      follow = Math.max(follow, tagDamage(t.id!, 1))
  // Even with ample income, does the fastest visible clear leave
  // enough time to redraw? A charged badge can save the critical click.
  const rebuild = follow - grip - Math.min(refill, r.deck)
  return rebuild > clearWindow(x, forced, true, Infinity).clicks
}

// A basic draw must leave a click to play the hit. Spare clicks can
// supply its missing credits. Never assume a particular card is on top.
export function setupDamage(x: Context, action: 'credit' | 'draw') {
  if (flatlineBlocked(x.v)) return false
  const { corp: c, runner: r } = x.v
  const count = tags(x)
  if (!x.hard || !x.strategy.shared || !count || c.clicks < 2) return false
  if (action === 'credit') return c.hand.some(f => lethalTagDamage(x, f, 'fund'))
  if (c.deck <= 2) return false
  const pool = remainingDeck(x.v)
  return !!pool && Object.keys(pool).some(id => pool[id] > 0 && tagDamage(id, count) > r.hand.length &&
    (cards[id].cost ?? 0) <= c.credits + c.clicks - 2)
}

// Rank the same destination before playing the lockdown and when the
// engine asks for its server. The operation has left HQ at that prompt.
export function psiCover(x: Context, site: Server, operation?: Face) {
  const risk = x.strategy.breach(site, operation)
  if (!risk?.hit) return 0
  const { corp: c, runner: r } = x.v
  const bank = c.credits - (spec(operation)?.cost ?? 0)
  const guard = scoringDefense(x, site, bank)
  const reserve = bank - guard.paid
  if (guard.stop || guard.tax > r.credits + 2 || reserve < 1) return 0
  const finish = site.root.some(t => isAgenda(t) && c.points + (spec(t).points ?? 0) >= c.goal &&
    left(t) <= 3 && left(t) < reserve)
  if (!finish && risk.win < 0.25) return 0
  return 6 + 3 * risk.win + (finish ? 3 : 0) - Math.min(2, guard.tax / 3)
}

// Score the operation once higher-priority agendas and mission objectives
// have had a chance to claim it. No assumed access to the Runner’s hand.
export function playOperation(x: Context, f: Face, installed?: Face): Plan {
  const { v, hard, m } = x
  const { corp: c, runner: r } = v
  const id = f.id!
  const style = m.corpStyle
  const grip = flatlineBlocked(v) ? Infinity : r.hand.length
  const money = c.credits
  if (x.opponent?.list && cardHints[id]?.psi === 'endRun' && spec(f).subtypes.includes('lockdown')) {
    if (c.clicks !== 1) return skip
    const score = Math.max(...v.servers.map(s => psiCover(x, s, f)))
    return score ? plan(score, 'Protect the server that benefits most.') : skip
  }
  if (x.opponent?.list && cardHints[id]?.clearVirusTarget) return clearOne(x, installed)
  if (cardHints[id]?.scoreAsAgenda) return plan(26, 'Score the operation for extra agenda points.')
  if (cardHints[id]?.tagDamage && lethalTagDamage(x, f, 'now'))
    return plan(tagDamage(id, tags(x)) > grip ? 80 : 79, damage)
  // Spending the last tag on a surviving Runner costs both the payoff
  // and the pressure to clear it. Keep it for a later damage window.
  if (hard && x.strategy.shared && tags(x) === 1 && cardHints[id]?.tagDamage?.spendsTag &&
      tagDamage(id, 1) <= grip) {
    if (pressureAfterHit(x, f, tagDamage(id, 1)))
      return plan(10, 'Force the Runner to rebuild while another tag is likely.')
    return skip
  }
  if (historicalMeat.has(id)) {
    // Keep the combo together. Two hits separated by a Runner turn
    // often just buy a few draws while the Runner clears the tag.
    const hit = tagDamage(id, tags(x)) + meatBonus(v)
    if (meatShield(v) === Infinity || !hit) return skip
    return plan(r.deck && c.deck > 3 && r.handSize >= hit ? 1 : 10, damage)
  }
  const h = cardHints[id], give = h?.giveTags
  if (give?.trace !== undefined || h?.traceMarginTags !== undefined || give?.requiresTag) {
    const terminal = spec(f).subtypes.includes('terminal')
    if (terminal && c.clicks > 1) return skip
    const price = spec(f).cost ?? 0
    const base = give?.trace ?? h?.traceMarginTags
    const bid = base === undefined ? 0 : traceBoostNeeded(v, base)
    const bank = money - price - bid
    if (bank < 0) return skip
    const added = give?.base ?? 1
    const follow = { ...x, v: { ...v, runner: { ...r, tags: tags(x) + added },
      corp: { ...c, clicks: c.clicks - 1, credits: bank } } }
    if (!terminal && c.clicks > 1 && c.hand.some(t => tagDamage(t.id!, tags(follow)) &&
        lethalTagDamage(follow, t, 'now'))) return plan(78, damage)
    if (terminal || h?.traceMarginTags !== undefined)
      return plan(style?.punish || !tags(x) ? 13 : 4, 'A tag can enable a follow-up attack on the Runner or their rig.')
    const payoff = c.clicks > 1 && c.hand.some(t => t.id === 'closed_accounts' && r.credits > 3)
    return plan(payoff ? 12 : give?.requiresTag && style?.punish ? 8 : 1,
      'A tag can enable a follow-up attack on the Runner or their rig.')
  }
  switch (id) {
    case 'closed_accounts':
      return r.credits ? plan(Math.min(14, 2 + r.credits), 'Drain the tagged Runner’s credits.') : skip
    case 'neural_emp':
    case 'punitive_counterstrike': {
      const trace = id === 'punitive_counterstrike'
      const points = trace ? stolenLastTurn(v) : 1
      if (!points) return skip
      const hit = points + (trace ? meatBonus(v) : 0)
      const need = 1 + Math.floor((grip + (trace ? meatShield(v) : 0)) / hit)
      const price = (spec(f).cost ?? 0) + (trace ? traceBoostNeeded(v, 5) : 0)
      if (price > money) return skip
      const copies = c.hand.filter(t => t.id === id).length
      if (need <= Math.min(c.clicks, copies) && need * price <= money + c.clicks - need)
        return plan(79, damage)
      return plan(trace && hit >= 2 && price <= 4 && meatShield(v) < hit ? 6 : 0, damage)
    }
    case 'end_of_the_line':
      return plan(10, damage)
    case 'mindscaping':
      return plan(9, economy)
    case 'measured_response':
      return plan(r.credits < 8 && grip < 4 ? 80 : 12, damage)
    case 'ip_enforcement':
      if (hard) {
        // The tag payment menu chooses the highest reachable point value.
        let install: Plan['install']
        for (const t of r.scored) {
          if (install && (spec(t).points ?? 0) <= (spec(install.agenda).points ?? 0)) continue
          install = recoverable(x, t) ?? install
        }
        return install ? { ...plan(33, 'Reclaim a stolen agenda and score it this turn.'), install } : skip
      }
      if (c.clicks < 3 || !x.roots.some(t => t.id === 'the_holo_man' && c.credits >= (t.rezzed ? 7 : 9)))
        return skip
      return r.scored.some((t) => (spec(t).points ?? 99) <= Math.min(tags(x), c.credits))
        ? plan(24, 'Take back a stolen agenda.')
        : skip
    case 'oppo_research':
      return plan(c.clicks === 1 ? 19 : -5, 'Give tags at the end of the turn to enable a follow-up.')
    case 'trust_operation':
      if (hard && (v.rig.some(t => !t.facedown && spec(t)?.type === 'resource') ||
          c.discard.some(t => spec(t).type === 'ice' || spec(t).type === 'asset')))
        return plan(12, 'Trash a resource and reuse a card in Archives without paying its rez cost.')
      return skip
    case 'bigger_picture':
      return plan(8, economy)
    case 'distributed_tracing':
      return plan(style?.punish ? 10 : 2, damage)
    case 'hypoxia':
      return plan(11, damage)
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
      if (x.opponent?.list && c.discard.includes(f))
        return plan(15, 'Take the credits from Archives while the operation still refunds the click.')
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
      const historical = historicalOperation(x, f, installed)
      if (historical) return historical
      // It costs two credits and leaves HQ before counting the hand.
      if (id === 'your_digital_life' && c.hand.length < 5) return skip
      if (spec(f).subtypes.includes('transaction'))
        return plan(c.credits < 13 ? 7.8 : 3, economy)
      return skip
  }
}
