import { cardMention } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import { cards, cardReference } from '../../catalog.ts'
import { trashResourcePayment } from '../../engine/actionTerms.ts'
import { paidActionTerms } from '../../ui/table/paidActionLog.ts'
import { namedCard, type StructuredLog, type Message } from '../../engine/logMessages.ts'
import { boardEvents, newLogMessages } from '../../logEvents.ts'
import type { Match } from '../../engine/match.ts'
import type { Action, ResourceChange, Side, BoardEvent, View } from '../../types.ts'

// Catch a rule that pays and finishes without identifying the result,
// even if its new wording is unknown to the transcript checks below.
export function checkPaymentClaims(game: Match) {
  if (game.winner) return
  for (const action of game.resources.pendingPaymentResults)
    assert.ok(game.decisionState().active.includes(action), 'Completed rule left an unclaimed payment')
}

function parts(message: Message) {
  return message.key === '@join'
    ? Object.values(message.args!).filter((m): m is Message => typeof m === 'object')
    : [message]
}

// Any action presented as one result and its declared costs must own
// exactly those events, across decisions, in each viewer's transcript.
export function checkActionLinks(lines: StructuredLog[], events: BoardEvent[]) {
  const links = new Map<number, Extract<BoardEvent, { role?: string }>[]>()
  for (const e of events) if ('role' in e && e.role) {
    assert.ok(e.owner && e.owner < e.at, 'Invalid action owner')
    const moves = links.get(e.owner) ?? []
    moves.push(e)
    links.set(e.owner, moves)
  }
  for (const [index, line] of lines.entries()) {
    const plan = paidActionTerms(line)
    if (!plan) continue
    const moves = links.get(index + 1) ?? []
    links.delete(index + 1)
    const result = moves.at(-1)
    const costs = moves.slice(0, -1)
    assert.ok(moves.length === plan.count + 1 && result?.role === 'result' &&
      costs.every(e => e.role === 'cost'), 'Missing or duplicate action link on ' + line.raw)
    assert.ok(costs.every(e => e.side === plan.side && e.zone === plan.costZone), 'Wrong cost on ' + line.raw)
    assert.ok(result.side === plan.targetSide && result.id && cardMention(plan.target, cards[result.id]),
      'Wrong result on ' + line.raw)
  }
  assert.equal(links.size, 0, 'Unclaimed action links')
}

function price(message?: Message) {
  const credits = message?.args?.credits
  if (typeof credits === 'object' && typeof credits.args?.n === 'number') return credits.args.n
}

function bankName(d: ResourceChange) {
  assert.ok(d.bankMessage?.key === '@card' && d.bankMessage.args?.[0] === d.bank, 'Wrong accounts on ' + d.source)
  return d.bankMessage
}

function account(d: ResourceChange) {
  return d.kind === 'credits' ? { key: '{n} from pool', args: { n: -d.amount } }
    : d.kind === 'runCredits' ? { key: '{n} from run credits', args: { n: -d.amount } }
    : { key: '{n} from {card}', args: { n: -d.amount, card: bankName(d) } }
}

// Walk the viewer's actual announcements independently of projected rows.
// A deferred cost can precede its result by several decisions. Only the
// atomic payment and bank announcements always carry the debit in this step.
export function checkPayments(previous: View, view: View, selected?: Action) {
  const paid = view.resources?.filter(d => d.reason === 'paid') ?? []
  const events = boardEvents(previous, view)
  const claimed = new Set<ResourceChange>()
  const withdrawals = new Set<ResourceChange>()
  let last = 0
  for (const [index, line] of newLogMessages(previous, view).entries()) {
    const at = previous.logCount! + index + 1
    const clauses = parts(line.message)
    const [head] = clauses
    const event = events.find(e => !e.offset && e.at === at)
    const debits = paid.filter(d => d.owner === at)
    const check = (side: Side, cost?: number, sourceId?: string) => {
      const funds = debits.filter(d => d.side === side)
      if (cost !== undefined) assert.equal(funds.reduce((n, d) => n - d.amount, 0), cost, 'Wrong total on ' + line.raw)
      // One allocation can debit each account only once. Private banks
      // without a public copy handle cannot be distinguished here.
      const accounts = funds.map(d => d.kind === 'storedCredits' ? d.bankUid : d.kind).filter(Boolean)
      assert.equal(new Set(accounts).size, accounts.length, 'Duplicated funding on ' + line.raw)
      for (const d of funds) {
        if (sourceId) assert.equal(d.sourceId, sourceId, 'Wrong payment source on ' + line.raw)
        claimed.add(d)
      }
    }
    // Equal-price activations on one card must retain ledger order.
    const checkOrder = () => {
      for (const d of debits) {
        const position = paid.indexOf(d) + 1
        assert.ok(position > last, 'Reordered payment on ' + line.raw)
        last = position
      }
    }
    if (head.key === 'Spent {credits} from {card}') {
      const bank = paid.filter(d => d.fundingAt === at)
      assert.equal(bank.length, 1, 'Missing or duplicated bank debit on ' + line.raw)
      const [d] = bank
      assert.equal(d.kind, 'storedCredits')
      assert.equal(-d.amount, price(head))
      assert.deepEqual(head.args?.card, bankName(d))
      assert.ok(typeof d.owner === 'number' && d.owner >= at)
      withdrawals.add(d)
      if (d.owner === at) claimed.add(d)
    } else if (event?.kind === 'play' || event?.kind === 'install') {
      // An effect can install another card at a discount. Its ordinary
      // menu price is irrelevant unless that was the selected action.
      const uid = event.kind === 'play' ? event.uid : event.handUid
      const cost = uid && selected?.card === uid && selected.kind === 'play' ? selected.creditCost : undefined
      check(event.side, typeof cost === 'number' ? cost : undefined, event.id)
    } else if (event?.kind === 'psi' || event?.kind === 'trace') {
      // Psi charges both players when bids are revealed. A trace charges
      // the Corp before asking the Runner. A reaction can pause either.
      for (const side of ['corp', 'runner'] as const) {
        const bidding = event.kind === 'psi' ? previous.psiBid?.uid === event.uid
          : previous.traceBid?.uid === event.uid && (side === 'runner' || previous.traceBid.corp === undefined)
        if (bidding || debits.some(d => d.side === side)) check(side, event[side])
      }
    } else if (event?.kind === 'run' && (event.break || event.bypass)) {
      const cost = clauses.map(price).find(n => n !== undefined)
      // A selected activation resolving here must own its cost. Answering
      // a later subroutine choice can finish a break that was already paid.
      const activated = event.break && selected?.card === event.break.source.uid &&
        (selected.breakCount || selected.breakQuote || selected.dynamic === 'auto-pump-and-break')
      if (debits.length || activated)
        check('runner', cost ?? 0, event.break?.source.id)
      checkOrder()
    } else if (debits.length && event?.kind === 'prevent' && event.effectMessage && price(event.effectMessage) !== undefined) {
      check(event.side, price(event.effectMessage), event.id)
    } else if (head.key === 'Corp rezzes {card} for {credits}' && (debits.length || selected?.kind === 'rez')) {
      check('corp', price(head))
      for (const d of debits) assert.deepEqual(head.args?.card, d.sourceMessage)
    } else if (head.key.startsWith('Corp advances ') && (debits.length || selected?.kind === 'advance')) {
      check('corp', 1)
    } else if (head.key === 'Runner removes {tags}' && (debits.length || selected?.kind === 'remove-tag')) {
      check('runner', price(clauses[1]) ?? 0)
    } else if (/^(Runner|Corp) (pays|spends) (?:\{\w+\} and )?\{credits\}/.test(head.key)) {
      // Some outcomes include a price after a payment trigger has
      // interrupted play. Atomic payment announcements never do.
      const included = line.kind !== 'economy' || head.key.includes('extra {server} access') ||
        head.key === 'Runner spends {credits}' || head.key === trashResourcePayment.key
      if (included && !debits.length) continue
      check(head.key.startsWith('Runner') ? 'runner' : 'corp', price(head))
      const source = clauses[1]?.key === '@card' && clauses[1].args?.[0]
      if (typeof source === 'string') for (const d of debits) {
        if (d.sourceId) assert.equal(d.sourceId, (cardReference(clauses[1]) ?? namedCard(source))?.id, 'Wrong source on ' + line.raw)
      }
      const sources = clauses.filter(m => m.key.startsWith('{n} from '))
      if (sources.length || (!included && debits.some(d => d.kind !== 'credits'))) {
        assert.deepEqual(debits.map(account), sources, 'Wrong accounts on ' + line.raw)
      }
      checkOrder()
    }
  }
  for (const d of paid) {
    assert.ok(d.amount < 0 && (d.kind === 'credits' || d.kind === 'runCredits' || d.kind === 'storedCredits'))
    if (d.fundingAt !== undefined) assert.ok(withdrawals.has(d), 'Bank debit without withdrawal')
    assert.ok(d.owner === 'payment' || claimed.has(d), 'Payment on unrelated line ' + d.owner + ' for ' + d.source)
  }
}
