import assert from 'node:assert/strict'
import { cards, cardReference } from '../../catalog.ts'
import { trashResourcePayment } from '../../engine/actionTerms.ts'
import { cardMention, creditMessage } from '../../engine/messages.ts'
import { paidActionTerms } from '../../ui/table/paidActionLog.ts'
import { namedCard, type Message } from '../../engine/logMessages.ts'
import { logWindow } from '../../logEvents.ts'
import type { ResourceChange, Side, View } from '../../types.ts'

function parts(message: Message) {
  return message.key === '@join'
    ? Object.values(message.args!).filter((m): m is Message => typeof m === 'object')
    : [message]
}

// A sample can end mid-payment, or start after the first cost. Check
// the children against their own visible owner, even across decisions.
function checkActionLinks(view: View) {
  const lines = logWindow(view)
  const offset = view.logCount! - lines.length
  const results = new Set<number>()
  const costs = new Map<number, number>()
  for (const e of view.events ?? []) {
    if (e.kind !== 'trash' || !e.role) continue
    assert.ok(e.owner && e.owner < e.at, 'Invalid action owner')
    if (e.owner <= offset) continue
    const line = lines[e.owner - offset - 1]
    const plan = paidActionTerms(line)
    assert.ok(plan, 'Unclaimed trash on ' + line.raw)
    assert.ok(!results.has(e.owner), 'Another trash after the action result')
    const count = costs.get(e.owner) ?? 0
    if (e.role === 'cost') {
      assert.ok(e.side === plan.side && e.zone === plan.costZone && count < plan.count, 'Wrong cost on ' + line.raw)
      costs.set(e.owner, count + 1)
    } else {
      assert.ok(e.side === plan.targetSide && e.id && cardMention(plan.target, cards[e.id]), 'Wrong result on ' + line.raw)
      if (view.events![0].at <= e.owner) assert.equal(count, plan.count, 'Missing cost on ' + line.raw)
      results.add(e.owner)
    }
  }
}

function price(message?: Message) {
  // A bypass appends the cost directly. A payment embeds the same
  // credit message in its credits argument.
  const nested = message?.args?.credits
  const credits = typeof nested === 'object' ? nested : message
  const n = credits?.args?.n
  if (typeof n === 'number' && (credits?.key === creditMessage(n).key || credits?.key === creditMessage(n, 'stealth').key))
    return n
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

// A single native frame carries a rolling transcript but deltas only
// for its own decision. Inspect the declared owners, never replay old
// payment captions as if those activations had been charged again.
export function checkPayments(view: View) {
  checkActionLinks(view)
  const paid = view.resources?.filter(d => d.reason === 'paid') ?? []
  const lines = logWindow(view)
  const offset = view.logCount! - lines.length
  const events = view.events ?? []
  const claimed = new Set<ResourceChange>()
  const withdrawals = new Set<ResourceChange>()
  let last = 0
  for (const [index, line] of lines.entries()) {
    const at = offset + index + 1
    if (!paid.some(d => d.owner === at || d.fundingAt === at)) continue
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
      check(event.side, undefined, event.id)
    } else if (event?.kind === 'psi' || event?.kind === 'trace') {
      for (const side of ['corp', 'runner'] as const)
        if (debits.some(d => d.side === side)) check(side, event[side])
    } else if (event?.kind === 'run' && (event.break || event.bypass)) {
      const cost = clauses.map(price).find(n => n !== undefined)
      check('runner', cost ?? 0, event.break?.source.id)
      checkOrder()
    } else if (debits.length && event?.kind === 'prevent' && event.effectMessage && price(event.effectMessage) !== undefined) {
      check(event.side, price(event.effectMessage), event.id)
    } else if (head.key === 'Corp rezzes {card} for {credits}') {
      check('corp', price(head))
      for (const d of debits) assert.deepEqual(head.args?.card, d.sourceMessage)
    } else if (head.key.startsWith('Corp advances ')) {
      check('corp', 1)
    } else if (head.key === 'Runner removes {tags}') {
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
    if (d.fundingAt !== undefined && d.fundingAt > offset) assert.ok(withdrawals.has(d), 'Bank debit without withdrawal')
    assert.ok(d.owner === 'payment' || (typeof d.owner === 'number' && d.owner <= offset) || claimed.has(d), 'Payment on unrelated line ' + d.owner + ' for ' + d.source)
  }
}
