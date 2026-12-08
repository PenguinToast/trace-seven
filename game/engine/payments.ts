import { reply, mechanic, domainQuestion, publish, type Owner } from './effects.ts'
import { cardName, creditMessage, labeled, msg } from './messages.ts'
import * as L from './logMessages.ts'
import type { Funding, Side } from '../types.ts'
import { duringRun, type CostReason, type Flow, type FundingOptions, type Game, type Piece } from './api.ts'
import type { Match } from './match.ts'
import { def, modifierSources, sub, title } from './pieces.ts'
import { attribution } from './resources.ts'
import type { ReactionWindow } from './reactions.ts'
import type { Occurrence } from './state.ts'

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
  return purpose === 'stealth' || (side === 'runner' && g.flags.freezePool) ? 0 : g[side].credits
}

function runCredits(g: Game, side: Side, purpose: string) {
  return side === 'runner' && purpose !== 'stealth' ? g.run?.credits ?? 0 : 0
}

// Affordability checks run for each prospective action. Avoid building
// a funding menu or ordering the sources until a cost is actually paid.
export function money(g: Game, side: Side, purpose: string, target?: Piece) {
  if (side === 'runner' && g.flags.noSpend) return 0
  let n = poolCredits(g, side, purpose) + runCredits(g, side, purpose)
  for (const p of creditSources(g, side, purpose, target)) n += p.counters.credit
  return n
}

// Only quote the balance at payment when all available credits are in
// the pool. Hosted and run credits can be allocated manually, and the
// pool may be frozen even if its balance equals the spendable total.
export function poolAfter(g: Game, side: Side, cost: number, available: number, purpose = '') {
  if (cost > 0 && available >= cost && available === poolCredits(g, side, purpose))
    return available - cost
}

function reportPoolChange(g: Match, side: Side, amount: number, source?: Piece | string, receipt?: 'credit' | 'system' | 'refund') {
  const change = g.resources.poolChange(side, amount, source)
  if (!change) return
  if (receipt === 'credit' || receipt === 'system') return change.announce(receipt)
  const { name } = change
  if (name) {
    g.log(L.lower(L.line(side, 'economy', L.gain(side, amount), L.card(name))))
    g.transcript.resolving(g.resources.publicOrigin(typeof source === 'object' ? source : undefined))
    return change.announce(receipt)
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

export function gain(g: Match, side: Side, n: number, causedBy?: Side, source?: Piece | string, receipt?: 'credit' | 'system' | 'refund') {
  if (n < 0 && side === 'runner') {
    if (g.flags.freezePool) return
    if (g.runner.credits && causedBy === 'corp') corpDemand(g)
  }
  const previous = g[side].credits
  g[side].credits = Math.max(0, previous + n)
  g.cascades.balance('credits', side, previous, g[side].credits)
  return reportPoolChange(g, side, g[side].credits - previous, source, receipt)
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
  if ('target' in payment) return { purpose: payment.purpose, target: payment.target }
  return { purpose: '', fees: 'fees' in payment ? payment.fees : undefined }
}

type Account = { source: 'run' | 'pool' | Piece; total: number; used: number }

// Only the paying seat sees this snapshot. Never put the private handle
// of a card accessed from HQ or R&D in payment context.
function funding(g: Match, payment: Payment, accounts: Account[], current: Account): Funding {
  const { side, amount } = payment
  const { purpose, target, fees } = creditTerms(payment)
  const cause = g.resources.costMessage(side, purpose, target, fees)
  const verb = payment.purpose === 'steal' ? 'Steal cost' : fees ? 'Run cost'
    : purpose === 'trash' ? 'Trash' : purpose === 'install' ? 'Install'
    : purpose === 'rez' ? 'Rez' : purpose === 'play' ? 'Play' : undefined
  const reasonMessage = verb ? cause && cause.key !== verb ? L.join([msg(verb), cause]) : msg(verb)
    : cause ?? msg('Payment')
  const at = accounts.indexOf(current)
  return {
    cost: amount,
    reason: L.english(reasonMessage), reasonMessage,
    restriction: purpose === 'stealth' ? 'stealth' : side === 'runner' && g.flags.freezePool ? 'locked' : undefined,
    sources: accounts.map(({ source, total, used }, i) => {
      const assigned = i < at ? used : undefined
      if (typeof source === 'string') return { kind: source, total, assigned }
      return {
        kind: 'card', uid: source.uid, total, assigned,
        recurring: !!def(source).recurring, trashOnEmpty: def(source).empty?.subEffect?.selfTrash,
      }
    }),
  }
}

// The default spends run credits first, followed by the initiating event,
// other eligible cards and finally the pool. Manual choices use the same
// order, and each choice must leave enough to complete the payment.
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
function allocation(data: Charge | Allocation) {
  let accounts = paymentAccounts(data)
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
  return { accounts, owed, available }
}

// These costs always belong to the transaction that quoted them. Its
// own interruption rule checks the target and any already-established price.
const paymentOwner: Partial<Record<NonNullable<Payment['purpose']>, string>> = {
  advance: 'basic-action', install: 'installation', play: 'play', rez: 'rez',
  run: 'run', steal: 'access', trash: 'access', psi: 'psi', trace: 'trace',
}

export function validateAllocation(data: Allocation, owner?: Owner) {
  const purpose = data.payment.purpose
  const required = purpose && paymentOwner[purpose]
  if (required && (!owner || !('mechanic' in owner) || owner.mechanic !== required))
    throw Error('Invalid ' + purpose + ' funding owner')
  allocation(data)
}

function fundingMenu(data: Allocation) {
  const { g, payment, assigned } = data
  const { accounts, owed, available } = allocation(data)
  const { side } = payment
  const { purpose, target } = creditTerms(payment)
  const a = accounts[assigned.length]
  const card = typeof a.source === 'string' ? undefined : a.source
  const label = card ? cardName(title(card)) : msg(a.source === 'run' ? 'Run credits' : 'Credit pool')
  const min = Math.max(0, owed - (available - a.total))
  const max = Math.min(owed, a.total)
  const numbers = Array.from({ length: max - min + 1 }, (_, i) => max - i)
  return g.choiceMenu(
    side,
    msg('Pay {0} · How many from {1} ({2} available)?', creditMessage(owed), label, a.total),
    numbers.map(n => ({
      value: JSON.stringify(['fund', card?.uid ?? a.source, purpose, target?.uid, n]),
      mode: n,
      ...labeled(msg('{0}₡ from {1}', n, label)),
    })),
    card ?? target, undefined, { funding: funding(g, payment, accounts, a) },
  )
}

// One cost, one checkpoint (CR 10.3.4). Synchronous effects can queue
// occurrences here too. Collect them in order before granting priority.
type PendingEvent = 'usedHardware' | 'badPub' | 'spendOutside' | 'spendInstalled'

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

export class Payments {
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
    const cause = g.resources.payment(purpose, target, fees)
    // A card's separate demands need their own receipt. Ordinary plays,
    // installs and rez costs already have an action entry. Keep the total
    // together even when a player allocates it across several accounts.
    const receipt = 'fees' in payment || payment.purpose === 'trash' ||
      (!payment.purpose || payment.purpose === 'cost' || payment.purpose === 'ability' || payment.purpose === 'stealth') &&
        !payment.receipt
    const charge = g.resources.paymentEntries()
    const funds: L.Message[] = []
    let outside = false, installed = false, companion = false
    for (const { source, used } of accounts) {
      if (!used) continue
      const announcedBank = charge.spend(side, used, cause, source)
      if (source === 'pool') {
        if (funds.length) funds.push(L.text('{n} from pool', { n: used }))
        g[side].credits -= used
        g.cascades.balance('credits', side, g[side].credits + used, g[side].credits)
      } else if (source === 'run') {
        g.run!.credits -= used
        outside = true
        if (receipt) funds.push(L.text('{n} from run credits', { n: used }))
      } else {
        source.counters.credit -= used
        if (side === 'runner') {
          if (duringRun(g)) {
            outside = true
            if (source.card.type === 'hardware') this.note('usedHardware')
          }
          if (source.zone === 'installed') installed = true
        }
        if (!source.counters.credit && def(source).empty) this.emptied.add(source)
        if (sub(source, 'companion')) companion = true
        const card = L.card(title(source))
        if (receipt) funds.push(L.text('{n} from {card}', { n: used, card }))
        else {
          g.log({ ...L.line(undefined, 'economy', L.text('Spent {credits} from {card}', { credits: L.credits(used), card })),
            raw: 'Spent ' + used + ' from ' + title(source) })
          announcedBank()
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
      if ((payment.purpose === 'steal' || purpose === 'trash') && g.privateAccess)
        g.transcript.accessPayment(entry(L.text('Runner pays {credits} on access', { credits })), entry(paid, 'runner'))
      else g.log(entry(paid))
      charge.announce(typeof reason === 'object')
      if ('clicks' in payment && payment.clicks) g.transcript.detail({ kind: 'clicks', side, amount: -payment.clicks })
      if (typeof reason === 'object' && target) g.transcript.detail({ kind: 'boost', uid: target.uid })
    } else {
      switch (payment.purpose) {
        case 'install': case 'rez': case 'play': case 'advance': charge.defer(payment.purpose, payment.target); break
        case 'psi': case 'trace': charge.defer(payment.purpose); break
        case 'ability': case 'stealth': charge.defer('included', payment.target); break
        case 'cost': case undefined: charge.defer('included'); break
        default: throw Error('Missing payment receipt')
      }
    }
    if (outside) this.note('spendOutside')
    if (installed) {
      if (companion) g.flags.companion = (g.flags.companion || 0) + 1
      g.flags.spentCompanion = companion ? g.flags.companion : 0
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
    const payment: Payment = { side: 'corp', amount: 1, purpose: 'advance', target }
    return yield* Payments.allocate({ g, payment })
  }

  private static *allocate(data: Charge | Allocation, answer?: number): Flow {
    const { g, payment } = data
    const assigned = 'assigned' in data ? data.assigned : []
    const { accounts, ...balance } = allocation(data)
    while (balance.owed > 0) {
      const a = accounts[assigned.length]
      balance.available -= a.total
      const min = Math.max(0, balance.owed - balance.available)
      const max = Math.min(balance.owed, a.total)
      if (answer === undefined && min < max && g.manualFunding[payment.side])
        return yield* Payments.fundingSource({
          ...data, assigned, remaining: accounts.slice(assigned.length).map(account => account.source),
        })
      a.used = max - (answer ?? 0)
      answer = undefined
      balance.owed -= a.used
      assigned.push({ source: a.source, used: a.used })
    }
    const debit = Payments.debit(g, payment, accounts)
    if (payment.purpose !== 'advance') return yield* debit
    // The single credit comes from exactly one account. Keep just that
    // source through reactions, so the placement can credit its payer.
    const payer = accounts.find(a => a.used)!.source
    publish({ kind: 'advance-payer', payer: typeof payer === 'string' ? 'pool' : payer })
    return yield* debit
  }

  private static readonly allocated = reply((data: Allocation, index: number) =>
    Payments.allocate(data, index))

  private static readonly fundingSource = domainQuestion({ choose: 'funding-source' }, fundingMenu, Payments.allocated)

  private static *debit(g: Match, payment: Payment, accounts: Account[]): Flow {
    // No ability can intervene between allocation and debit. A restored
    // allocation runs under the same controller as its enclosing effect.
    const corpEffect = payment.side === 'runner' && g.effectController === 'corp'
    if (corpEffect) corpDemand(g)
    g.payments.spend(g, payment, accounts)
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
