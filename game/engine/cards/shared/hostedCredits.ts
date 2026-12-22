import type { Flow, Game, Piece } from '../../api.ts'
import { nativeCards } from '../../native.ts'

// A printed effect runs to its next interruptible instruction. The credit
// ledger, hidden information and registered card continuations stay here.
const rules = {
  reserve: 0, cashOut: 1, installment: 2, dailyCasts: 3, nico: 4, otto: 5, anthill: 6, crowdfunding: 7,
  sideHustle: 8, portfolio: 9, engagement: 10, trail: 11, jackpot: 12, trading: 13, dumont: 14,
  deposit: 15, interest: 16,
}
type Suspended = 'nico' | 'otto' | 'anthill' | 'crowdfunding' | 'sideHustle' | 'trading'
type Instruction =
  | { kind: 'reserve' | 'installment' | 'dailyCasts' | 'jackpot' | 'deposit'; amount: number }
  | { kind: 'cashOut' | 'engagement' | 'interest' }
  | { kind: Suspended; resolve: (child: Flow) => Flow; action?: 'install' | 'runStart' }
  | { kind: 'portfolio' | 'trail' | 'dumont'; follow: () => Flow | void }

const commands = ['done', 'trash', 'trashForBenefit', 'rememberAndTrash', 'tagBeforeTrash',
  'corpDraw', 'runnerDraw', 'extraClicks', 'followUp', 'returnAndInstall'] as const
type Command = typeof commands[number]
type Payment = {
  debit?: number; placed?: number; interest?: number; taken?: number; poolFirst?: boolean
  command: Command
}

const words = new Float64Array(6)
function payment(kind: keyof typeof rules, p: Piece | undefined, amount = 0, resume = false): Payment {
  const held = p?.counters.credit || 0
  const discarded = p?.zone === 'discard'
  const split = !!p?.marks.separateInterest
  if (nativeCards) {
    words[0] = rules[kind]
    words[1] = held
    words[2] = amount
    words[3] = Number(resume)
    words[4] = Number(discarded)
    words[5] = Number(split)
    if (nativeCards(6, words, 6)) return {
      debit: words[0], placed: words[1], interest: words[2], taken: words[3],
      poolFirst: !!words[4], command: commands[words[5]],
    }
  }

  // Browser rules use the same two phases as a native worker. Resuming
  // always reads the source again, after any replacements or tag reactions.
  if (resume) {
    switch (kind) {
      case 'nico': return { command: discarded ? 'corpDraw' : 'done' }
      case 'anthill': return { command: 'corpDraw' }
      case 'otto': return { command: 'extraClicks' }
      case 'crowdfunding': case 'sideHustle': return { command: 'runnerDraw' }
      case 'trading': return { command: held ? 'done' : 'trash' }
      default: throw Error('Unexpected hosted credit continuation')
    }
  }
  const take = (limit: number, poolFirst = false, last: Command = 'done', more: Command = 'done'): Payment =>
    ({ taken: Math.min(limit, held), poolFirst, command: held <= limit ? last : more })
  switch (kind) {
    case 'reserve': return take(amount)
    case 'cashOut': return take(held)
    case 'installment': return take(amount, false, 'trash')
    case 'dailyCasts': return take(amount, true, 'trash')
    case 'nico': return take(3, false, 'trashForBenefit', discarded ? 'corpDraw' : 'done')
    case 'otto': return take(2, true, 'trashForBenefit')
    case 'anthill': return take(4, true, 'trashForBenefit', 'corpDraw')
    case 'crowdfunding': return take(1, false, 'trashForBenefit')
    case 'engagement': return take(2, true, 'rememberAndTrash')
    case 'sideHustle': return held + 1 >= 6
      ? { placed: 1, taken: held + 1, poolFirst: true, command: 'trashForBenefit' }
      : { placed: 1, command: 'done' }
    case 'trail': return held + 1 === 3
      ? { placed: 1, taken: 3, command: 'followUp' } : { placed: 1, command: 'done' }
    case 'portfolio': return held ? take(1, true) : { placed: 1, command: 'followUp' }
    case 'jackpot': return amount <= held ? { taken: amount, command: 'trash' } : { command: 'done' }
    case 'trading': return { taken: Math.min(6, held), command: 'tagBeforeTrash' }
    case 'dumont': return take(held, true, 'returnAndInstall')
    case 'deposit': return { debit: amount, placed: amount, interest: !split && held + amount >= 6 ? 2 : 0, command: 'done' }
    case 'interest': return { interest: held >= 6 ? 2 : 0, command: 'done' }
  }
}

function* finish(g: Game, p: Piece | undefined, command: Command): Flow {
  switch (command) {
    case 'done': return
    case 'corpDraw': return yield* g.draw('corp', 1)
    case 'runnerDraw': return yield* g.draw('runner', 1)
    case 'extraClicks': return g.changeClicks('corp', 2, p)
    case 'rememberAndTrash': case 'trash':
      if (!p) throw Error('Missing payout source')
      if (command === 'rememberAndTrash') g.delayForTurn(p)
      return yield* g.trash(p)
    default: throw Error('Missing payout continuation')
  }
}

// Historical saves retain each card's existing state, including the two
// draw effects that never needed a source after the trash finished.
export function afterPayout(g: Game, kind: Suspended, p?: Piece): Flow {
  return finish(g, p, payment(kind, p, 0, true).command)
}

export function* hostedCredits(g: Game, p: Piece, instruction: Instruction): Flow {
  const { debit, placed, interest, taken, poolFirst, command } = payment(
    instruction.kind, p, 'amount' in instruction ? instruction.amount : 0)
  if (debit) g.gain(p.owner, -debit, p)
  if (placed) g.store(p, placed, 'action' in instruction ? instruction.action : undefined)
  if (interest) g.store(p, interest)
  if (instruction.kind === 'deposit') delete p.marks.separateInterest
  if (taken) g.withdraw(p, taken, poolFirst ? 'poolFirst' : undefined)
  switch (command) {
    case 'trashForBenefit': case 'tagBeforeTrash':
      if (!('resolve' in instruction)) throw Error('Missing suspended payout effect')
      return yield* instruction.resolve(command === 'tagBeforeTrash' ? g.tag(1, false, p) : g.trash(p))
    case 'returnAndInstall': case 'followUp': {
      if (!('follow' in instruction)) throw Error('Missing payout effect')
      if (command === 'returnAndInstall') g.move(p, 'hand')
      const child = instruction.follow()
      if (child) return yield* child
      return
    }
    default: return yield* finish(g, p, command)
  }
}
