import { nativePayments } from './native.ts'
import { nativeAllocation } from './nativePayments.ts'
import { nativeAdvice, nativeDebit } from './nativeDebits.ts'
import { declaresRule } from '../reboot.ts'
import type { GainReceipt } from './transcript.ts'
import { reply, mechanic, domainQuestion, positionAt, publish, type Owner } from './effects.ts'
import { InvalidPick } from './errors.ts'
import { cardName, creditMessage, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import { orderedFundingPlan } from './fundingPlan.ts'
import type { Funding, FundingPlan, Side } from '../types.ts'
import { duringRun, type CostReason, type Decision, type Flow, type FundingOptions, type Game, type Piece, type RunEventCost } from './api.ts'
import type { Match } from './match.ts'
import { def, modifierSources, sub } from './pieces.ts'
import { attribution } from './resources.ts'
import { poolRestriction } from './requirements.ts'
import type { ReactionWindow } from './reactions.ts'
import type { Occurrence } from './state.ts'

export const advanceCost = 1

export function creditSources(g: Game, side: Side, purpose: string, target?: Piece) {
  return g.activeCards(side).filter(p =>
    p.counters.credit > 0 &&
    (purpose !== 'stealth' || sub(p, 'stealth')) &&
    def(p).creditFor?.(g, p, purpose, target),
  )
}

// Some credits are just waiting to pay out. Only a usable source can
// trigger Shackleton during an encounter.
export function canSpendOutsidePool(g: Game) {
  return !!g.run?.credits || !!creditSources(g, 'runner', '').length || g.rig.some(t => {
    if (!t.faceup) return false
    const d = def(t)
    return (d.abilities || d.breaker || d.on?.encounter) && !!creditSources(g, 'runner', 'ability', t).length
  })
}

function poolCredits(g: Game, side: Side, purpose: string) {
  return poolRestriction(g, side, purpose) ? 0 : g[side].credits
}

function runCredits(g: Game, side: Side, purpose: string) {
  return side === 'runner' && purpose !== 'stealth' ? g.run?.credits ?? 0 : 0
}

// Affordability checks run for each prospective action. Avoid building
// a funding menu or ordering the sources until a cost is actually paid.
export function money(g: Game, side: Side, purpose: string, target?: Piece, removing?: Piece[]) {
  if (side === 'runner' && (g.flags.noSpend || g.run?.flags.noSpend)) return 0
  let n = poolCredits(g, side, purpose) + runCredits(g, side, purpose)
  for (const p of creditSources(g, side, purpose, target)) {
    if (removing?.includes(p) || (p.host && removing?.includes(p.host))) continue
    n += p.counters.credit
  }
  return n
}

// An event can use credits that cannot pay a server toll. Quote whether
// at least one allocation leaves enough for the run, without choosing it.
export function runFunds(g: Game, play?: RunEventCost) {
  const available = g.money('runner', 'run')
  if (!play?.cost) return available
  const playOnly = creditSources(g, 'runner', 'play', play.event)
    .filter(p => !def(p).creditFor?.(g, p, 'run'))
  let shared = play.cost
  for (const p of playOnly) shared -= p.counters.credit
  let remaining = available - Math.max(0, shared)
  // Installed-credit reactions resolve before the event. Count each
  // guaranteed pool reward once, even if several sources qualify.
  if (playOnly.length && !g.flags.freezePool) {
    for (const p of g.activeCards('runner')) {
      const rule = def(p)
      if (rule.creditRewardIncome && playOnly.some(s => s.zone === 'installed' && rule.creditReward?.(g, p, s)))
        remaining += rule.creditRewardIncome
    }
  }
  return remaining
}

// Only quote the balance at payment when all available credits are in
// the pool. Hosted and run credits can be allocated manually, and the
// pool may be frozen even if its balance equals the spendable total.
export function poolAfter(g: Game, side: Side, cost: number, available: number, purpose = '') {
  if (cost > 0 && available >= cost && available === poolCredits(g, side, purpose))
    return available - cost
}

function reportPoolChange(g: Match, side: Side, amount: number, source?: Piece | string, receipt?: GainReceipt) {
  const change = g.resources.poolChange(side, amount, source)
  if (!change) return
  if (typeof receipt === 'object') return change.announce(receipt.at, receipt.activation)
  const { name } = change
  if (name) {
    const entry = g.effect('gain', L.lower(L.line(side, 'economy', L.gain(side, amount), L.card(name))), change.origin)
    g.transcript.resolving(entry, g.resources.publicOrigin(typeof source === 'object' ? source : undefined))
    return change.announce(entry, receipt)
  }
}

// These modifiers grant credits of their own, even while a different
// card is causing a payment, loss or reveal.
export function modifierCredits(g: Match, key: 'corpDemand' | 'revealCredit') {
  let total = 0
  for (const p of modifierSources(g, key)) {
    const n = def(p).mod?.[key]?.(g, p) ?? 0
    if (n) reportPoolChange(g, 'corp', n, p)
    total += n
  }
  g.corp.credits += total
}

function corpDemand(g: Match) {
  if (duringRun(g)) modifierCredits(g, 'corpDemand')
}

export function gain(g: Match, side: Side, n: number, causedBy?: Side, source?: Piece | string, receipt?: GainReceipt) {
  if (n < 0 && side === 'runner') {
    if (g.flags.freezePool) return
    if (g.runner.credits && causedBy === 'corp') corpDemand(g)
  }
  const previous = g[side].credits
  g[side].credits = Math.max(0, previous + n)
  g.cascades.balance('credits', side, previous, g[side].credits)
  const change = g[side].credits - previous
  const outcome = reportPoolChange(g, side, change, source, receipt)
  if (change > 0 && side === 'corp') {
    const card = typeof source === 'object' ? source : g.effectSource
    if (card && !g.flags.firstCorpIncome) {
      g.flags.firstCorpIncome = 1
      if (g.observes('firstCorpIncome')) g.payments.note('firstCorpIncome')
    }
    if (card && !def(card).on?.cardIncome && g.observes('cardIncome')) g.payments.note('cardIncome')
  }
  if (change < 0) {
    if (side === 'runner') poolEmpty(g)
    else for (const t of g.activeCards('runner')) {
      const reward = def(t).corpLossReward
      if (reward) g.gain('runner', reward, t)
    }
  }
  return outcome
}

function poolEmpty(g: Match) {
  if (!g.runner.credits && g.observes('noCredits')) g.payments.note('noCredits')
  if (g.runner.credits || g.flags.poolEmpty) return
  const payees = g.activeCards('runner').filter(p => def(p).poolEmptyReward)
  if (payees.length || g.deckIncludes('runner', d => !!d.poolEmptyReward)) g.flags.poolEmpty = 1
  for (const p of payees) g.gain('runner', def(p).poolEmptyReward!, p)
}

export function* gainFrom(g: Match, source: Piece, n: number): Flow {
  g.gain(source.owner, n, source)
  if (n > 0 && (source.card.type === 'agenda' || source.card.type === 'operation'))
    return yield* g.emit('agendaOpCredit', source)
}

type Payment =
  | ({ side: Side; amount: number } & FundingOptions)
  | { side: 'runner'; amount: number; purpose: 'steal' | 'run'; fees: Piece[] }
  | { side: 'corp'; amount: 1; purpose: 'advance'; target: Piece }

// Bids, fees and ordinary costs all use unrestricted credits. Retain the
// credit restriction in semantic menu keys so historical offers still match.
function creditTerms(payment: Payment) {
  if ('reason' in payment && payment.reason === 'removeTag') return { purpose: 'removeTag' }
  if ('target' in payment) return { purpose: payment.purpose, target: payment.target }
  return { purpose: payment.purpose === 'trace' ? 'trace' : '', fees: 'fees' in payment ? payment.fees : undefined }
}

type Account = { source: 'run' | 'pool' | Piece; total: number; used: number }

// Keep the order of the saved accounts separate from the order in which
// we'd spend their credits. An older split may already have assigned zero
// to a source, or spent part of it. Only plan the unassigned remainder.
const priority = {
  run: 0, event: 1, upkeep: 2, recurring: 3, hosted: 4, pool: 5,
  stealthEvent: 6, stealthRecurring: 7, stealthBank: 8, empty: 9,
} as const

// The install is paid before the incoming card is active. Its first qualifying
// spend still counts for the turn. Flag a tradeoff only if the remaining
// sources can cover the cost and no earlier assignment already forfeits it.
function installReward(g: Match, payment: Payment, accounts: Account[], at: number, owed: number) {
  if (g.timingVersion < 8 || payment.side !== 'runner' || payment.purpose !== 'install') return
  const { target } = payment
  const earns = def(target).creditReward
  if (!earns) return
  const forfeits = new Set<Account>()
  let safe = 0
  for (const [i, account] of accounts.entries()) {
    const { source } = account
    if (typeof source !== 'string' && source.zone === 'installed' && earns(g, target, source)) {
      if (account.used) return
      if (i >= at) forfeits.add(account)
    } else if (i >= at) safe += account.total
  }
  if (forfeits.size && safe >= owed) return forfeits
}

function paymentAdvice(g: Match, payment: Payment, accounts: Account[], at: number, owed: number) {
  const remaining = accounts.slice(at)
  const pool = remaining.find(a => a.source === 'pool')
  const running = payment.side === 'runner' && duringRun(g)
  // Never consult unrezzed cards. This choice can only avoid a reaction
  // if no outside credits have been assigned and the pool can pay in full.
  const warning = running && pool && pool.total >= owed && !accounts.slice(0, at).some(a => a.used)
    ? g.activeCards('corp').find(p => p.rezzed && def(p).on?.spendOutside &&
        def(p).when?.spendOutside?.(g, p) !== false)?.id
    : undefined

  const active = g.activeCards(payment.side)
  const bonuses = active.filter(p => def(p).creditReward)
  const legacy = g.timingVersion < 7
  const stealthSources = remaining.filter(({ source }) => typeof source !== 'string' && sub(source, 'stealth'))
  // The Runner may install a Stealth ability during this run. Consult
  // their original list, never the order of the stack or hidden Corp cards.
  const mayNeedStealth = !legacy && payment.side === 'runner' && stealthSources.length > 0 &&
    (active.some(p => def(p).stealthCost) || g.deckIncludes('runner', d => !!d.stealthCost))

  if (nativePayments) return nativeAdvice(g, payment, accounts, at, owed, running, warning, bonuses, mayNeedStealth)
  const forfeits = installReward(g, payment, accounts, at, owed)
  const parts: { account: Account; rank: number; amount: number }[] = []
  for (const account of remaining) {
    // Only version 8 recordings ranked sources to save this bonus.
    if (g.timingVersion === 8 && forfeits?.has(account)) continue
    const { source, total } = account
    if (typeof source === 'string') {
      parts.push({ account, rank: warning && source === 'pool' ? -1 : priority[source], amount: total })
      continue
    }
    const rule = def(source)
    const event = source.card.type === 'event'
    // Keep an optional first-use bonus visible as a tradeoff, even
    // without a Stealth cost. The reward check below offers it.
    const stealth = sub(source, 'stealth') && (running || !rule.recurring) &&
      (legacy || mayNeedStealth || (source.zone === 'installed' && bonuses.some(p => def(p).creditReward!(g, p, source))))
    const rank = stealth
      ? event ? priority.stealthEvent : rule.recurring ? priority.stealthRecurring : priority.stealthBank
      : event ? priority.event : rule.recurring ? priority.recurring : priority.hosted
    const excess = rule.creditUpkeep ? Math.max(0, total - rule.creditUpkeep + 1) : 0
    const last = rule.empty?.subEffect?.selfTrash ? 1 : 0
    if (excess) parts.push({ account, rank: priority.upkeep, amount: excess })
    if (total > excess + last) parts.push({ account, rank, amount: total - excess - last })
    if (last) parts.push({ account, rank: priority.empty, amount: last })
  }

  const split = new Map<Account, number>()
  let left = owed
  for (const { account, amount } of parts.sort((a, b) => a.rank - b.rank)) {
    const spend = Math.min(left, amount)
    split.set(account, (split.get(account) ?? 0) + spend)
    left -= spend
    if (!left) break
  }
  // Consider all alternatives before assigning even the first credit.
  // An earlier source could otherwise spend the whole cost and hide
  // a useful option on a later card.
  const rewards = new Map<Account, string[]>()
  const fromPool = pool ? split.get(pool) ?? 0 : 0
  // A flexible split can change the total Stealth spent only when the
  // unassigned sources include both Stealth and ordinary credits.
  let ask = !!warning || (mayNeedStealth && stealthSources.length < remaining.length)
  for (const account of remaining) {
    const { source, total } = account
    if (typeof source === 'string') continue
    const suggested = split.get(account) ?? 0
    const rule = def(source)
    if (!suggested && source.zone === 'installed') {
      const missed = bonuses.filter(p => {
        const earns = def(p).creditReward!
        return earns(g, p, source) && !accounts.some(a =>
          (a.used || split.has(a)) && typeof a.source !== 'string' &&
          a.source.zone === 'installed' && earns(g, p, a.source))
      })
      if (missed.length) rewards.set(account, [...new Set(missed.map(p => p.id))])
    }
    if (sub(source, 'stealth') && pool) {
      if (suggested > 0 && rule.creditUpkeep && total >= rule.creditUpkeep) ask = true
      // Older lines paused before a mid-run install or draining the pool.
      if (legacy && fromPool > 0 && (running && payment.purpose === 'install' || fromPool === pool.total)) ask = true
    }
    if (rule.empty?.subEffect?.selfTrash && owed >= total && suggested >= total - 1) ask = true
  }
  // An incoming card can justify a pause. Don't reveal its strategy in
  // the funding panel or change the usual order of the suggested split.
  return { split, warning, rewards, ask: ask || rewards.size > 0 || !!forfeits }
}

// Only the paying seat sees this snapshot. Never put the private handle
// of a card accessed from HQ or R&D in payment context.
function funding(g: Match, payment: Payment, accounts: Account[], at: number, owed: number): Funding {
  const { side, amount } = payment
  const { purpose, target, fees } = creditTerms(payment)
  const cause = g.resources.costMessage(side, purpose, target, fees)
  const verb = payment.purpose === 'steal' ? 'Steal cost' : fees ? 'Run cost'
    : payment.purpose === 'trace' ? 'Trace' : purpose === 'trash' ? 'Trash' : purpose === 'install' ? 'Install'
    : purpose === 'rez' ? 'Rez' : purpose === 'play' ? 'Play' : undefined
  const reasonMessage = verb ? cause && cause.key !== verb ? L.join([msg(verb), cause]) : msg(verb)
    : cause ?? msg('Payment')
  const { split, warning, rewards } = paymentAdvice(g, payment, accounts, at, owed)
  return {
    cost: amount,
    warning,
    reason: L.english(reasonMessage), reasonMessage,
    restriction: poolRestriction(g, side, purpose),
    sources: accounts.map((account, i) => {
      const { source, total, used } = account
      const share = i < at ? { assigned: used } : { suggested: split.get(account) ?? 0 }
      if (typeof source === 'string') return { kind: source, total, ...share }
      return {
        kind: 'card', uid: source.uid, total, ...share, rewards: rewards.get(account),
        stealth: sub(source, 'stealth') || undefined,
        recurring: !!(def(source).recurring || def(source).recurringAmount), trashOnEmpty: def(source).empty?.subEffect?.selfTrash,
      }
    }),
  }
}

// The pool is always last so a player can specify every card's exact
// contribution. Each choice must leave enough to complete the payment.
type Charge = { g: Match; payment: Payment }
export type Allocation = Charge & {
  assigned: Pick<Account, 'source' | 'used'>[]
  remaining: Account['source'][]
}

function paymentAccounts({ g, payment }: Charge) {
  const { side } = payment
  const { purpose, target } = creditTerms(payment)
  const accounts: Account[] = []
  const temporary = runCredits(g, side, purpose)
  if (temporary) accounts.push({ source: 'run', total: temporary, used: 0 })
  const sources = creditSources(g, side, purpose, target)
  const event = g.run?.source
  if (event?.card.type === 'event' && sources.indexOf(event) > 0) {
    sources.splice(sources.indexOf(event), 1)
    sources.unshift(event)
  }
  for (const p of sources) accounts.push({ source: p, total: p.counters.credit, used: 0 })
  const pool = poolCredits(g, side, purpose)
  if (pool) accounts.push({ source: 'pool', total: pool, used: 0 })
  return accounts
}

// Only the source order and choices belong to this payment. Until its
// atomic debit, balances and eligibility still come from the live board.
// The unassigned suffix starts with the account the player is looking at.
function allocation(data: Charge | Allocation, settle = false, answer?: number) {
  let accounts = paymentAccounts(data)
  if (nativePayments) return nativeAllocation(accounts, data.payment.amount, 'assigned' in data ? data : undefined, settle, answer)
  let owed = data.payment.amount
  if (!Number.isSafeInteger(owed) || owed <= 0) throw Error('Invalid outstanding payment')
  let available = accounts.reduce((sum, a) => sum + a.total, 0)
  if ('assigned' in data) {
    const { assigned, remaining } = data
    const offered = accounts
    const eligible = new Map(offered.map(a => [a.source, a]))
    if (!remaining.length || assigned.length + remaining.length !== accounts.length || eligible.size !== accounts.length)
      throw Error('Invalid funding sources')
    const event = data.g.run?.source
    const sources = [...assigned.map(a => a.source), ...remaining]
    accounts = sources.map((source, i) => {
      const account = eligible.get(source)
      const expected = offered[i].source
      // The run, its initiating event and the pool have fixed precedence.
      // Other cards can be enumerated differently after an engine update.
      if (!account || !Number.isSafeInteger(account.total) || account.total <= 0 ||
          source !== expected && (typeof expected === 'string' ||
          expected === event && event.card.type === 'event')) throw Error('Invalid funding source')
      eligible.delete(source)
      if (i < assigned.length) {
        const { used } = assigned[i]
        if (!Number.isSafeInteger(used) || used < 0 || used > account.total || used >= owed)
          throw Error('Invalid funding commitment')
        account.used = used
        owed -= used
        available -= account.total
      }
      return account
    })
    // A saved decision must offer at least two legal amounts. An exhausted
    // account or a forced payment would have been settled automatically.
    if (remaining.length < 2 || available <= owed) throw Error('Invalid funding decision')
  }
  if (available < owed) throw Error('Unpayable cost')
  let at = 'assigned' in data ? data.assigned.length : 0
  let min = 0, max = 0
  while (owed > 0) {
    const a = accounts[at]
    min = Math.max(0, owed - (available - a.total))
    max = Math.min(owed, a.total)
    if (!settle || answer === undefined && min !== max) break
    if (answer !== undefined && (answer < min || answer > max)) throw new InvalidPick('That action is unavailable')
    a.used = answer ?? max
    answer = undefined
    available -= a.total
    owed -= a.used
    at++
  }
  return { accounts, owed, available, at, min, max }
}

// These costs always belong to the transaction that quoted them. Its
// own interruption rule checks the target and any already-established price.
const paymentOwner: Partial<Record<NonNullable<Payment['purpose']>, string>> = {
  advance: 'basic-action', install: 'installation', play: 'play', rez: 'rez',
  run: 'run', steal: 'access', trash: 'access', psi: 'psi', trace: 'trace',
}

export function validateAllocation(data: Allocation, owner?: Owner) {
  const purpose = data.payment.purpose
  const { g, payment } = data
  if ('trashCost' in payment && payment.trashCost) {
    if (!g.quotesBreakFees || payment.purpose !== 'ability' || payment.side !== 'runner' ||
        !owner || !('card' in owner) || !declaresRule(payment.target.id, owner.card) ||
        !def(payment.target).trashesForPayment || !g.installed('runner').includes(payment.trashCost))
      throw Error('Invalid installed card in funding cost')
  }
  const required = purpose && paymentOwner[purpose]
  if (required && (!owner || !('mechanic' in owner) || owner.mechanic !== required))
    throw Error('Invalid ' + purpose + ' funding owner')
  allocation(data)
}

function fundingMenu(data: Allocation) {
  const { g, payment, assigned } = data
  const { accounts, owed, min, max } = allocation(data)
  const { side } = payment
  const { purpose, target } = creditTerms(payment)
  const a = accounts[assigned.length]
  const card = typeof a.source === 'string' ? undefined : a.source
  const label = card ? cardName(card) : msg(a.source === 'run' ? 'Run credits' : 'Credit pool')
  const numbers = Array.from({ length: max - min + 1 }, (_, i) => max - i)
  return g.choiceMenu(
    side,
    msg('Pay {0} · How many from {1} ({2} available)?', creditMessage(owed), label, a.total),
    numbers.map(n => ({
      // Older bids and tag removals had no source-specific restriction.
      // Keep their replay identity when quoting the now eligible accounts.
      value: JSON.stringify(['fund', card?.uid ?? a.source,
        purpose === 'trace' || purpose === 'removeTag' ? '' : purpose, target?.uid, n]),
      mode: n,
      ...labeled(msg('{0}₡ from {1}', n, label)),
    })),
    card ?? target, undefined, { funding: funding(g, payment, accounts, assigned.length, owed) },
  )
}

// One cost, one checkpoint (CR 10.3.4). Synchronous effects can queue
// occurrences here too. Collect them in order before granting priority.
type PendingEvent = 'noCredits' | 'noGrip' | 'runnerAddedAgenda' | 'firstCorpIncome' | 'spendStealth' | 'avoidedTag' | 'firstRunClickLost' | 'cardIncome' | 'usedHardware' | 'badPub' | 'spendOutside' | 'spendInstalled'

function paymentMessage(side: Side, reason: CostReason | { strength: number } | 'run' | 'steal' | undefined, credits: L.Message, count?: number) {
  const clicks = L.clicks(count ?? 0)
  if (typeof reason === 'object') return L.text('Runner pays {credits} for +{n} strength', { credits, n: reason.strength })
  switch (reason) {
    case 'steal': return L.text('Runner pays {credits} to steal', { credits })
    case 'run': return L.text('Runner pays {credits} to run', { credits })
    case 'trash': return count ? L.text('Corp spends {clicks} and {credits} to trash', { clicks, credits })
      : L.text('Runner pays {credits} to trash', { credits })
    case 'expend': return L.text('Corp spends {clicks} and {credits} to expend', { clicks, credits })
    case 'avoidTag': return L.text('Runner pays {credits} to avoid {tags}', { credits, tags: L.tags(1) })
    case 'avoidCore': return L.text('Runner spends {clicks} and {credits} to avoid {damage}', { clicks, credits, damage: L.damage(1, 'core') })
    case 'giveTags': return L.text('Corp pays {credits} to give {n} more tags', { credits, n: 2 })
    case 'removeClick': return L.text('Corp pays {credits} to remove another click', { credits })
    case 'gainClick': return L.text('Corp pays {credits} to gain a click', { credits })
    case 'shuffle': return L.text('Corp pays {credits} to shuffle another card away', { credits })
    default: return count ? L.text(side === 'corp' ? 'Corp spends {clicks} and {credits}' : 'Runner spends {clicks} and {credits}', { clicks, credits })
      : L.text(side === 'corp' ? 'Corp pays {credits}' : 'Runner pays {credits}', { credits })
  }
}

// The trigger window records whose bid actually caused this interruption.
// This distinguishes a settled debit from an unfinished allocation even
// when both players happened to commit the same price.
export function bidPaymentEvent(contest: 'psi' | 'trace', side: Side) {
  return contest + '-' + side + '-payment'
}

// Settle the private account totals before applying any change to the board.
// Receipt snapshots must still see each account immediately before its debit.
function debitAccounts(g: Match, payment: Payment, accounts: Account[]) {
  const running = duringRun(g)
  if (nativePayments) return nativeDebit(g, payment, accounts, running)
  const runner = payment.side === 'runner'
  const triggers = { outside: false, poolEmpty: false, stealth: false, companion: false,
    installed: false, hardware: false, program: false }
  let owed = payment.amount
  for (const account of accounts) {
    const { source, total, used } = account
    const current = source === 'run' ? g.run?.credits : source === 'pool' ? g[payment.side].credits : source.counters.credit
    if (current !== total || !Number.isSafeInteger(used) || used < 0 || used > total)
      throw Error('Invalid funding commitment')
    if (!used) continue
    owed -= used
    account.total -= used
    if (source === 'pool') triggers.poolEmpty = runner && account.total === 0
    else if (source === 'run') triggers.outside = true
    else {
      triggers.stealth ||= sub(source, 'stealth')
      if (!runner) continue
      triggers.companion ||= sub(source, 'companion')
      triggers.installed ||= source.zone === 'installed'
      if (running) {
        triggers.outside = true
        triggers.hardware ||= source.card.type === 'hardware'
        triggers.program ||= source.card.type === 'program'
      }
    }
  }
  if (owed !== 0) throw Error('Unpayable cost')
  return triggers
}

export class Payments {
  // A combined cost must finish before a run click can empty the
  // pool. Balances cannot change during allocation. In older saved
  // payments where the grid already fired the pool will be empty.
  static deferredClicks(g: Match, payment: Payment) {
    if (!('clicks' in payment) || !payment.clicks || !payment.amount ||
        payment.side !== 'runner' || !g.runner.credits || !g.run) return 0
    return g.activeCards('corp').some(p => p.server === g.run!.server && def(p).onRunClickLoss)
      ? payment.clicks : 0
  }

  // Bound to a single question. Never carry the player's split into
  // another payment, even if a reaction immediately asks for the same cost.
  private static splits = new WeakMap<Allocation, Account[]>()
  private events = new Set<PendingEvent>()
  private emptied = new Set<Piece>()
  private playCost?: Occurrence[]

  note(event: PendingEvent) {
    this.events.add(event)
  }

  get pending() {
    return this.events.size > 0 || this.emptied.size > 0
  }

  private spend(g: Match, payment: Payment, accounts: Account[]) {
    const { side, amount } = payment
    const { purpose, target, fees } = creditTerms(payment)
    const debit = debitAccounts(g, payment, accounts)
    if (target && def(target).tracksStealth && purpose === 'ability')
      target.marks.stealthPaid = Number(debit.stealth)
    const cause = g.resources.payment(purpose, target, fees)
    // A card's separate demands need their own receipt. Ordinary plays,
    // installs and rez costs already have an action entry. Keep the total
    // together even when a player allocates it across several accounts.
    const receipt = 'fees' in payment || payment.purpose === 'trash' ||
      (!payment.purpose || payment.purpose === 'cost' || payment.purpose === 'ability' || payment.purpose === 'stealth') &&
        !payment.receipt
    const charge = g.resources.paymentEntries()
    const funds: L.Message[] = []
    for (const { source, used, total } of accounts) {
      if (!used) continue
      const announcedBank = charge.spend(side, used, cause, source)
      if (source === 'pool') {
        if (funds.length) funds.push(L.text('{n} from pool', { n: used }))
        g[side].credits = total
        g.cascades.balance('credits', side, g[side].credits + used, g[side].credits)
      } else if (source === 'run') {
        g.run!.credits = total
        if (receipt) funds.push(L.text('{n} from run credits', { n: used }))
      } else {
        source.counters.credit = total
        if (def(source).recurringAmount)
          source.marks.spentRecurring = (source.marks.spentRecurring ?? 0) + used
        if (def(source).tracksCreditUsed) source.marks.creditUsed = g.serial
        if (debit.program && source.card.type === 'program' && g.run?.source && def(g.run.source).tracksProgramUse)
          g.run.flags['used:' + source.uid] = 1
        if (!total && def(source).empty) this.emptied.add(source)
        const card = L.card(source)
        if (receipt) funds.push(L.text('{n} from {card}', { n: used, card }))
        else {
          const entry = g.effect('funding', { ...L.line(undefined, 'economy', L.text('Spent {credits} from {card}', { credits: L.credits(used), card })),
            raw: 'Spent ' + used + ' from ' + L.english(card) })
          announcedBank(entry)
        }
      }
    }
    if (receipt) {
      const reason = 'fees' in payment ? payment.purpose : payment.purpose === 'trash' ? 'trash' :
        'reason' in payment ? payment.reason : undefined
      const credits = L.credits(amount, purpose === 'stealth')
      const entry = (paid: L.Message, viewer?: Side) =>
        L.lower(L.line(side, 'economy', paid, ...attribution(cause, viewer), ...funds))
      const paid = paymentMessage(side, reason, credits, 'clicks' in payment ? payment.clicks : undefined)
      const origin = g.resources.logOrigin(cause)
      const owner = (payment.purpose === 'steal' || purpose === 'trash') && g.privateAccess
        ? g.transcript.accessPayment(entry(L.text('Runner pays {credits} on access', { credits })), entry(paid, 'runner'), origin)
        : g.effect('payment', entry(paid), origin)
      charge.announce(owner, typeof reason === 'object')
      if ('clicks' in payment && payment.clicks) g.transcript.detail(owner, { kind: 'clicks', side, amount: -payment.clicks })
    } else {
      switch (payment.purpose) {
        case 'install': case 'rez': case 'play': case 'advance': charge.defer(payment.purpose, payment.target); break
        case 'psi': case 'trace': charge.defer(payment.purpose); break
        case 'ability': case 'stealth': charge.included(payment.target); break
        case 'cost': case undefined: charge.included(); break
        default: throw Error('Missing payment receipt')
      }
    }
    if (debit.hardware) this.note('usedHardware')
    if (debit.poolEmpty) poolEmpty(g)
    if (g.run && side === 'runner' && debit.stealth &&
        (g.deckIncludes('runner', d => !!d.on?.spendStealth) || g.rig.some(t => !!def(t).on?.spendStealth))) {
      g.run.flags.stealthSpends = (g.run.flags.stealthSpends || 0) + 1
      if (g.run.flags.stealthSpends === 1) this.note('spendStealth')
    }
    if (debit.outside) this.note('spendOutside')
    if (debit.installed) {
      if (debit.companion) g.flags.companion = (g.flags.companion || 0) + 1
      g.flags.spentCompanion = debit.companion ? g.flags.companion : 0
      g.flags.spendInstalled = (g.flags.spendInstalled || 0) + 1
      this.note('spendInstalled')
    }
  }

  private outcomes() {
    const batch: Occurrence[] = Array.from(this.events, event => ({ event }))
    this.events.clear()
    for (const p of this.emptied) {
      if (p.zone === 'installed' && !p.counters.credit)
        batch.push({ event: 'empty', target: p, intrinsic: def(p).empty && true })
    }
    this.emptied.clear()
    return batch
  }

  *settle(g: Match, event = 'payment'): Flow {
    const batch = this.outcomes()
    if (batch.length) return yield* g.triggers({ event, batch })
  }

  // Additional play costs supply a checkpoint of their own. Include the
  // payment in it, or settle it alone if that cost produced no checkpoint.
  combine(window: ReactionWindow): ReactionWindow {
    if (!this.playCost) return window
    const batch = [...this.playCost, ...(window.batch ?? [window])]
    this.playCost = undefined
    return { ...window, batch }
  }

  *finishPlayCost(g: Match): Flow {
    if (this.playCost) return yield* g.triggers({ event: 'payment', batch: [] })
  }

  *fund(g: Match, payment: Payment): Flow {
    if (payment.amount <= 0) return
    return yield* Payments.allocate({ g, payment })
  }

  *advance(g: Match, target: Piece): Flow {
    const payment: Payment = { side: 'corp', amount: advanceCost, purpose: 'advance', target }
    return yield* Payments.allocate({ g, payment })
  }

  // Reject the whole request before resuming the interrupted effect. The
  // wire supplies amounts, never eligibility, balances or prior commitments.
  static plan(decision: Decision, index: number, plan: FundingPlan) {
    const invalid = () => { throw new InvalidPick('That action is unavailable') }
    const snapshot = decision.funding
    if (!snapshot || !Array.isArray(plan)) return invalid()
    const ordered = orderedFundingPlan(snapshot, plan)
    if (!ordered?.length || decision.options[index]?.mode !== ordered[0].amount) return invalid()
    const { choice, selection } = positionAt(decision)
    if (choice.choose !== 'funding-source') return invalid()
    const data = selection as Allocation
    if (data.payment.side !== decision.side || data.payment.amount !== snapshot.cost ||
        decision.side === 'runner' && (data.g.flags.noSpend || data.g.run?.flags.noSpend)) return invalid()
    const { accounts } = allocation(data)
    const at = data.assigned.length
    if (snapshot.sources.length !== accounts.length) return invalid()
    for (const [i, a] of accounts.entries()) {
      const offered = snapshot.sources[i]
      const source = typeof a.source === 'string' ? a.source : a.source.uid
      if ((offered.uid ?? offered.kind) !== source || offered.total !== a.total ||
          offered.assigned !== (i < at ? a.used : undefined)) return invalid()
      if (i >= at) a.used = ordered[i - at].amount
    }
    Payments.splits.set(data, accounts)
  }

  private static *allocate(data: Charge | Allocation, answer?: number): Flow {
    const { g, payment } = data
    const { accounts, at, owed } = allocation(data, true, answer)
    if (owed) {
      // A manual review always opens fundingMenu, which computes the
      // suggestion with its validated source order. Avoid quoting it twice.
      const advice = g.reviewPayments(payment.side) ? undefined : paymentAdvice(g, payment, accounts, at, owed)
      if (!advice || advice.ask)
        return yield* Payments.fundingSource({
          g, payment, assigned: accounts.slice(0, at).map(({ source, used }) => ({ source, used })),
          remaining: accounts.slice(at).map(account => account.source),
        })
      for (const [account, amount] of advice.split) account.used = amount
    }
    return yield* Payments.debit(g, payment, accounts)
  }

  private static readonly allocated = reply((data: Allocation, { decision, index }: { decision: Decision; index: number }) => {
    const split = Payments.splits.get(data)
    if (!split) {
      const amount = decision.options[index].mode
      if (typeof amount !== 'number' || !Number.isSafeInteger(amount)) throw new InvalidPick('Invalid payment')
      return Payments.allocate(data, amount)
    }
    Payments.splits.delete(data)
    return Payments.debit(data.g, data.payment, split)
  })

  private static readonly fundingSource = domainQuestion({ choose: 'funding-source' }, fundingMenu, Payments.allocated, true)

  private static *debit(g: Match, payment: Payment, accounts: Account[]): Flow {
    if (payment.purpose === 'advance') {
      // Retain the single payer through reactions until placement.
      const payer = accounts.find(a => a.used)!.source
      publish({ kind: 'advance-payer', payer: typeof payer === 'string' ? 'pool' : payer })
    }
    // No ability can intervene between allocation and debit. A restored
    // allocation runs under the same controller as its enclosing effect.
    const corpEffect = payment.side === 'runner' && g.effectController === 'corp'
    if (corpEffect) corpDemand(g)
    const clicks = Payments.deferredClicks(g, payment)
    g.payments.spend(g, payment, accounts)
    if (clicks) g.changeClicks('runner', -clicks, undefined, 'included')
    // CR 1.16.10b. The same installed card may provide credits and be
    // trashed for the ability. Both costs precede either set of reactions.
    if (payment.purpose === 'ability' && payment.trashCost) {
      if (g.payments.pending) g.payments.playCost = g.payments.outcomes()
      return yield* g.trashAsCost(payment.trashCost)
    }
    const demand = payment.purpose === 'steal' && !corpEffect
    if (g.payments.pending) {
      if (payment.purpose === 'play' && def(payment.target).payExtra) g.payments.playCost = g.payments.outcomes()
      else if (demand) return yield* Payments.stealFee.resolve({ g }, g.payments.settle(g))
      else if (payment.purpose === 'psi' || payment.purpose === 'trace')
        return yield* g.payments.settle(g, bidPaymentEvent(payment.purpose, payment.side))
      else return yield* g.payments.settle(g)
    }
    if (demand) corpDemand(g)
  }
  // A steal fee imposed on an ordinary access counts after payment. A
  // Corp effect that initiated the access already counted the same cost.
  private static readonly stealFee = mechanic('steal-fee', function* ({ g }: { g: Match }): Flow { corpDemand(g) }, child => child.event === 'payment')
}
