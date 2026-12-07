import type { DamageType, Side } from '../types.ts'
import type { Flow, Game, Piece } from './api.ts'
import type { Intent } from './intents.ts'

// A variable amount was determined by play, e.g. the counters on a card
// just trashed. Its value belongs to this instance of the instruction.
type Amount = number | 'variable'
type Sourced =
  | { do: 'deal-damage'; damageType: DamageType; amount: Amount }
  | { do: 'gain-credits-from-card' | 'store-credits' | 'remove-tags' | 'boost-strength'; amount: number }
  | { do: 'gain-clicks'; side: Side; amount: number }
  | { do: 'place-advancement'; amount: Amount }
  | { do: 'run-server'; server: 'hq' | 'rd' | 'archives' }
  | { do: 'trash-self' | 'trigger-operation-credit-gain' }

export type Result = { card: string } & (
  | Sourced
  | { do: 'draw' | 'lose-credits'; side: Side; amount: number }
  | { do: 'gain-credits'; side: Side; amount: Amount }
  | { do: 'gain-credits-and-draw'; side: Side; credits: number; cards: number }
  | { do: 'give-tags'; amount: Amount }
  | { do: 'add-access' | 'take-bad-publicity' | 'remove-bad-publicity'; amount: number }
  | { do: 'shuffle'; side: Side }
  | { do: 'breach'; server: 'hq' | 'rd' | 'archives' }
  | { do: 'trash-faceup' | 'force-encounter' | 'jack-out' | 'end-run' }
)

// A cost may have moved the source already. Validate its identity without
// repeating eligibility checks against the new zone or an interrupted run.
const sources: Record<Sourced['do'], true> = {
  'deal-damage': true, 'gain-credits-from-card': true, 'store-credits': true,
  'remove-tags': true, 'boost-strength': true, 'gain-clicks': true,
  'place-advancement': true, 'run-server': true, 'trash-self': true, 'trigger-operation-credit-gain': true,
}
const targets = { 'place-advancement': true, 'trash-faceup': true, 'force-encounter': true }

export type ResultFacts<I extends Result> = { g: Game }
  & (I extends Sourced ? { p: Piece } : unknown)
  & (I extends { do: keyof typeof targets } ? { target: Piece } : unknown)
  & (I extends { amount: 'variable' } ? { amount: number } : unknown)

type Facts = { g: Game; p?: Piece; target?: Piece; amount?: number }

function piece(card?: Piece) {
  if (!card || typeof card.uid !== 'string' || !card.uid || !card.id || card.card?.id !== card.id)
    throw Error('Missing card for printed instruction')
  return card
}

function count(n: Amount, facts: Facts) {
  if (n !== 'variable') return n
  if (facts.amount === undefined || !Number.isSafeInteger(facts.amount) || facts.amount < 0)
    throw Error('Invalid variable instruction amount')
  return facts.amount
}

// Credit gains attributed to a card can trigger other abilities. A plain
// pool change never implicitly acquires the current effect's source.
function apply(rule: Result, facts: Facts): Flow<unknown> | void {
  const { g, p, target } = facts
  switch (rule.do) {
    case 'draw': return g.draw(rule.side, rule.amount)
    case 'gain-credits': return g.gain(rule.side, count(rule.amount, facts))
    case 'gain-credits-from-card': return g.gainFrom(piece(p), rule.amount)
    case 'lose-credits': return g.gain(rule.side, -rule.amount)
    case 'gain-credits-and-draw':
      g.gain(rule.side, rule.credits)
      return g.draw(rule.side, rule.cards)
    case 'store-credits':
      g.store(piece(p), rule.amount)
      return
    case 'gain-clicks': return g.changeClicks(rule.side, rule.amount, piece(p))
    case 'deal-damage': return g.damage(count(rule.amount, facts), rule.damageType, piece(p))
    case 'give-tags': return g.tag(count(rule.amount, facts))
    case 'remove-tags': return g.removeTags(rule.amount, piece(p))
    case 'take-bad-publicity': return g.badPublicity(rule.amount)
    case 'remove-bad-publicity': return g.badPublicity(-rule.amount)
    case 'place-advancement': return g.placeAdvancement(piece(target), count(rule.amount, facts), piece(p))
    case 'boost-strength': return g.boost(piece(p), rule.amount)
    case 'trash-self': return g.trash(piece(p))
    case 'trash-faceup': return g.trash(piece(target), true)
    case 'trigger-operation-credit-gain': return g.emit('agendaOpCredit', piece(p))
    case 'shuffle': return g.shuffle(rule.side)
    case 'force-encounter': return g.encounterIce(piece(target))
    case 'breach': return g.breach(rule.server)
    case 'run-server': return g.makeRun(rule.server, piece(p))
    case 'add-access':
      g.run!.extra += rule.amount
      return
    case 'jack-out': return g.jackOut()
    case 'end-run': return g.endRun()
  }
}

// A pending result retains the number promised when it was created. A
// changed side, damage type, card or other instruction needs a migration.
// Only result() declarations opt in, never similarly named custom rules.
const declarations = new Set<string>()
type Primitive = { intent: Result; validate: (facts: Facts) => void; resolve: (facts: Facts) => Flow; cleanup?: undefined }

export function primitive(intent: Result, register: true): Primitive | undefined
export function primitive(intent: Intent): Primitive | undefined
export function primitive(intent: Intent, register = false): Primitive | undefined {
  if (!('do' in intent) || !intent.card) return
  const shape: [string, string | boolean | null][] = []
  for (const [key, value] of Object.entries(intent).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)) {
    if (typeof value === 'number') {
      if (!Number.isSafeInteger(value) || value < 0) return
      shape.push([key, null])
    } else if (typeof value === 'string' || typeof value === 'boolean') shape.push([key, value])
    else return
  }
  const key = JSON.stringify(shape)
  if (register) declarations.add(key)
  else if (!declarations.has(key)) return
  const rule = intent as Result
  return {
    intent: rule,
    validate(facts) {
      if (!facts?.g || typeof facts.g !== 'object') throw Error('Missing game for printed instruction')
      if ('amount' in rule) count(rule.amount, facts)
      if (Object.hasOwn(sources, rule.do)) piece(facts.p)
      if (Object.hasOwn(targets, rule.do)) piece(facts.target)
    },
    resolve: function* (facts): Flow {
      const effect = apply(rule, facts)
      if (effect) yield* effect
    },
  }
}
