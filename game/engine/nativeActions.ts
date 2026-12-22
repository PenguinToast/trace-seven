// Marshal only the facts needed for selection. Neither a card's handle
// nor its private choice value crosses the native boundary.
import type { ProgramInstall } from '../programInstall.ts'
import type { Option } from './api.ts'
import { InvalidInstall } from './errors.ts'
import type { Stop } from './timing.ts'
import type { runCosts } from './run.ts'
import { nativeActions } from './native.ts'

const operation = {
  basics: 1, target: 2, select: 3, priority: 4, rez: 5, shortcut: 6,
  programs: 7, programPlan: 8, replacements: 9, discount: 10, ice: 11,
  start: 12, clicks: 13, pool: 14, advancement: 15, purge: 16, refunds: 17, finish: 18,
  assessRez: 19, payRez: 20, iceRez: 21,
} as const
const local = nativeActions && new Float64Array(64)
export function buffer(length: number) {
  return local && length <= local.length ? local : new Float64Array(length)
}
export function decide(op: keyof typeof operation, words: Float64Array, length: number) {
  if (nativeActions!(operation[op], words, length)) throw Error('Invalid action facts for ' + op)
}

// A board can have any number of remotes. Keep the original server order
// and return each selected quote to its own execution and receipt callbacks.
export type BasicFacts = {
  runner: boolean; clicks: number; hand: number; limit: number; postpone: boolean
  deck: number; draws: number; tags: number; remove: number; tagMoney: number
  runMoney: number; sites: (ReturnType<typeof runCosts> | undefined)[]
}
export function nativeBasics(facts: BasicFacts) {
  const length = 13 + facts.sites.length * 3
  const words = buffer(length)
  words[0] = Number(facts.runner)
  words[1] = facts.clicks
  words[2] = facts.hand
  words[3] = facts.limit
  words[4] = Number(facts.postpone)
  words[5] = facts.deck
  words[6] = facts.draws
  words[7] = facts.tags
  words[8] = facts.remove
  words[9] = facts.tagMoney
  words[10] = facts.runMoney
  for (let i = 0; i < facts.sites.length; i++) {
    const site = facts.sites[i]!
    words[13 + i * 3] = site.clicks
    words[14 + i * 3] = site.fee
    words[15 + i * 3] = Number(!!site.restriction)
  }
  decide('basics', words, length)
  for (let i = 0; i < facts.sites.length; i++) if (words[15 + i * 3]) facts.sites[i] = undefined
  const mask = words[11]
  return {
    end: !!(mask & 1), discard: words[12], draw: !!(mask & 2),
    remove: !!(mask & 4), purge: !!(mask & 8), sites: facts.sites, price: facts.remove,
  }
}

// Translate numeric protocol values here so callers can name the reason
// independently of a localized message or the bridge representation.
const targetReasons = [undefined, 'clicks', 'credits', 'hq'] as const
const rezReasons = [undefined, 'ice', 'outsideRezWindow'] as const
const shortcuts = [undefined, 'printed', 'single'] as const

export function nativeTarget(clicks: number, money: number, hand: number, hq: number, full: number, discount: number) {
  const words = buffer(9)
  words[0] = clicks
  words[1] = money
  words[2] = hand
  words[3] = hq
  words[4] = full
  words[5] = discount
  decide('target', words, 9)
  return { price: words[6], reason: targetReasons[words[7]], alternative: !!words[8], money }
}

export function nativeSelect(options: Option[], different: boolean, first: boolean,
  used: (o: Option) => boolean, runEvent: (o: Option) => boolean) {
  const length = options.length + 2
  const words = buffer(length)
  words[0] = Number(different)
  words[1] = Number(first)
  for (let i = 0; i < options.length; i++) {
    const o = options[i]
    let flags = different && used(o) ? 1 : 0
    if (first && o.kind === 'run') flags |= 2
    if (first && o.kind === 'play' && runEvent(o)) flags |= 4
    words[2 + i] = flags
  }
  decide('select', words, length)
  let keep = 0
  for (let i = 0; i < options.length; i++) if (words[2 + i]) options[keep++] = options[i]
  options.length = keep
  return options
}

const stops = {
  'start-window': 1, response: 2, 'encounter-ice': 3, movement: 4, inward: 5,
  initiation: 6, 'approach-ice': 6, 'approach-server': 6, 'end-window': 6,
} as const satisfies Record<Stop, number>

export function nativePriority(stop: Stop, corp: boolean, displaced: boolean) {
  const words = buffer(4)
  words[0] = stops[stop]
  words[1] = Number(corp)
  words[2] = Number(displaced)
  decide('priority', words, 4)
  const flags = words[3]
  return { phase: flags & 4 ? 'movement' : stop, rez: !!(flags & 1), score: !!(flags & 2) }
}

export function nativeRez(ice: boolean, asNonIce: boolean, approach: boolean, sameIce: boolean, window: boolean) {
  const words = buffer(6)
  words[0] = Number(ice)
  words[1] = Number(asNonIce)
  words[2] = Number(approach)
  words[3] = Number(sameIce)
  words[4] = Number(window)
  decide('rez', words, 6)
  return rezReasons[words[5]]
}

export function nativeShortcut(o: Option, count: number, granted: boolean, shared: boolean, printed: boolean) {
  const words = buffer(10)
  words[0] = Number(granted)
  words[1] = Number(shared)
  words[2] = Number(printed)
  words[3] = Number(!!o.terms?.boardPrice)
  words[4] = Number(o.kind === 'ability')
  words[5] = count
  words[6] = Number(!!o.playWarning)
  words[7] = Number(o.abilityMode !== undefined)
  words[8] = Number(o.abilityOrder !== undefined)
  decide('shortcut', words, 10)
  return shortcuts[words[9]]
}

// Both the picker and the final plan operate on one row per installed
// program. Hosts outside the rig (e.g. ice) can never be selected here.
const programWidth = 7
function writePrograms(words: Float64Array, offset: number, programs: ProgramInstall['programs'],
  removed: Set<string>, host?: string) {
  const slots = new Map(programs.map((p, i) => [p.uid, i]))
  for (let i = 0; i < programs.length; i++) {
    const program = programs[i]
    const row = offset + programWidth * i
    words[row] = program.memory
    words[row + 1] = program.credits
    words[row + 2] = program.discount
    words[row + 3] = program.host ? slots.get(program.host) ?? -1 : -1
    words[row + 4] = Number(removed.has(program.uid))
    words[row + 5] = Number(program.uid === host)
  }
}

export function nativeProgramFunding(memory: number, shortfall: number, programs: ProgramInstall['programs'],
  removed: Set<string>, host: string | undefined, review: boolean) {
  const length = 4 + programs.length * programWidth
  const words = buffer(length)
  words[0] = memory
  words[1] = shortfall
  words[2] = Number(review)
  writePrograms(words, 4, programs, removed, host)
  decide('programs', words, length)
  const targets: number[] = []
  if (review) for (let i = 0; i < programs.length; i++)
    if (words[10 + i * programWidth]) targets.push(i)
  return { funded: !review && !!words[3], targets }
}

export function nativeProgramPlan(quote: ProgramInstall, selected: string[], host?: string) {
  const length = 5 + quote.programs.length * programWidth
  const words = buffer(length)
  words[0] = quote.memory
  words[1] = quote.maxMemory
  words[2] = quote.cost
  words[3] = quote.credits
  writePrograms(words, 5, quote.programs, new Set(selected), host)
  decide('programPlan', words, length)
  return !!words[4]
}

export function nativeReplacements<T extends { uid: string }>(
  cards: T[], selected: string[], required: string[], minimum: number,
) {
  const slots = new Map(cards.map((p, i) => [p.uid, i]))
  const offset = 4 + cards.length
  const length = offset + required.length + selected.length
  const words = buffer(length)
  words[0] = cards.length
  words[1] = minimum
  words[2] = required.length
  for (let i = 0; i < required.length; i++) words[offset + i] = slots.get(required[i]) ?? -1
  for (let i = 0; i < selected.length; i++) words[offset + required.length + i] = slots.get(selected[i]) ?? -1
  decide('replacements', words, length)
  switch (words[3]) {
    case 1: throw new InvalidInstall('Trash at least ' + minimum + ' ice to afford this install')
    case 2: throw new InvalidInstall('Include every card this install replaces')
    case 3: throw new InvalidInstall('Choose distinct cards from the same server and zone')
  }
  const result = new Array<T>(selected.length)
  for (let i = 0; i < cards.length; i++) if (words[i + 4]) result[words[i + 4] - 1] = cards[i]
  return result
}

export function nativeDiscount(total: number, full: number, remaining: number, protectAdditional: boolean,
  available: number, pool: number, rez: number) {
  const words = buffer(9)
  words[0] = total
  words[1] = full
  words[2] = remaining
  words[3] = Number(protectAdditional)
  words[4] = available
  words[5] = pool
  words[6] = rez
  decide('discount', words, 9)
  return { preferred: words[7], minimum: words[8] }
}

export function nativeIceCosts(fee: number, count: number, removable: number, free: boolean, tax: number,
  floor: number, available: number) {
  const words = buffer(10)
  words[0] = fee
  words[1] = count
  words[2] = removable
  words[3] = Number(free)
  words[4] = tax
  words[5] = floor
  words[6] = available
  decide('ice', words, 10)
  return { cheapest: words[7], minimum: words[8], empty: words[9] }
}
