import { cards, type Card } from '../catalog.ts'
import { cardName, english, joinMessages, msg, named, validMessageData, type Message } from '../engine/messages.ts'
import { replayCaption } from '../engine/promoteReplay.ts'
import { raid, type Heist } from '../heist/model.ts'
import { boardRaid, heistCards, prizeId, systemId } from '../heist/physical.ts'
import { corpPlans } from '../heist/plans.ts'
import { control } from '../heist/systems.ts'
import { winLabels, type WinCondition } from '../outcomes.ts'
import { captionPrefix } from './decisionCaptions.ts'

// One-time conversion only. Never infer a missing design from a private deck,
// a later reveal or the other player's perspective.
const shared = new Set(heistCards.map(c => c.title))
const ordinary = Object.values(cards).filter(c => shared.has(c.title))
const titles = new Map<string, number>()
for (const c of Object.values(cards))
  for (const { title } of [c, ...c.faces]) titles.set(title, (titles.get(title) ?? 0) + 1)

export class Blocked extends Error {}

export function historicalOutcome(reason: unknown): WinCondition {
  const match = Object.keys(winLabels).find(k => winLabels[k as WinCondition] === reason)
  if (!match) throw new Blocked('unknown outcome')
  return match as WinCondition
}

// Only the rewind index still has prose. Names in a list may contain commas.
// Accept the two-card form only when there is exactly one complete reading.
export function historicalLabel(raw: string): Message {
  if (raw.startsWith(captionPrefix)) return JSON.parse(raw.slice(captionPrefix.length))
  if (raw === 'Trash any number of cards from HQ · Decline')
    return joinMessages([msg('Trash any number of cards from HQ'), msg('Decline')])
  const picks = /^(Advance|Shuffle) · (.+)$/.exec(raw)
  if (picks && !titles.has(picks[2])) {
    const pair = picks[2].split(', ')
    if (pair.length === 2 && pair.every(s => titles.get(s) === 1))
      return joinMessages([msg(picks[1]), joinMessages(pair.map(s => msg('@card', s)), ', ')])
  }
  const sabotage = /^Sabotage (\d+) · Choose cards to trash · (.+)$/.exec(raw)
  if (sabotage && titles.get(sabotage[2]) === 1)
    return joinMessages([msg('Sabotage {0} · Choose cards to trash', Number(sabotage[1])), msg('@card', sabotage[2])])
  return replayCaption(raw)
}

const amount = /^\{(0|n)\} (?:cards?|(?:stealth |recurring )?credits?|clicks?|memory units?|tags?|(?:agenda )?points?|(?:agenda |advancement |power |virus |bad publicity )?counters?)$/
const diviner = 'Do 1 net damage. If you trash a card this way with a printed play or install cost that is an odd number, end the run. (0 is not odd.)'
const plans = new Set(Object.values(corpPlans).map(plan => plan.title))

function opaque(text: string, parent?: Message, slot?: string): Message {
  const first = parent?.args?.[0]
  if (parent?.key === '@join' && slot === '1' && typeof first === 'object' &&
      first.key === 'Scouted {server}' && english(first) === 'Scouted HQ' && plans.has(text)) return msg(text)
  if (shared.has(text) && ((parent?.key === 'Access {0}' && slot === '0') ||
      (parent?.key === 'Runner steals {card}' && slot === 'card'))) return msg('@card', text)
  // Early logs always used the plural, even at one. Preserve that spelling.
  const rez = /^Corp rezzes (.+) for 1 credits$/.exec(text)
  if (!parent && rez && titles.get(rez[1]) === 1)
    return named('Corp rezzes {card} for {credits}', { card: msg('@card', rez[1]), credits: named('{n} credits', { n: 1 }) })
  const score = /^(Corp scores|Runner steals) (.+) · 1 points$/.exec(text)
  if (!parent && score && titles.get(score[2]) === 1)
    return joinMessages([named(score[1] === 'Corp scores' ? 'Corp scores {card}' : 'Runner steals {card}', { card: msg('@card', score[2]) }),
      named('{points}', { points: named('{n} points', { n: 1 }) })])
  throw new Blocked('unrecognized caption')
}

function decimal(value: string) {
  const n = Number(value)
  if (!Number.isSafeInteger(n) || String(n) !== value) throw new Blocked('unrecognized quantity')
  return n
}

export function messageMigration(heist?: Heist) {
  const available: Card[] = [...ordinary]
  if (heist && boardRaid(heist)) {
    const { corp, runner } = control(heist)
    for (const id of corp) available.push(cards[systemId(id, 'upgrade')])
    for (const id of runner) available.push(cards[systemId(id, 'hardware')])
    const target = raid(heist)
    if (target && !target.audit) available.push(cards[prizeId(target)])
  }
  function visit(m: Message, parent?: Message, slotName?: string): Message {
    const { key, args } = m
    if (!args) return m
    if (key === '@legacy') return visit(opaque(String(args[0]), parent, slotName))
    if (key === 'Set aside {0}' && typeof args[0] === 'object' &&
        args[0].key === '@legacy' && args[0].args?.[0] === 'faceup') return msg('Set aside faceup')
    if (key === '@card' && !args.id && shared.has(String(args[0]))) {
      const designs = available.filter(c => c.title === args[0])
      if (designs.length !== 1 || (heist && !boardRaid(heist))) throw new Blocked('ambiguous card')
      return cardName(designs[0])
    }
    if (key === 'Server {0}' && /^\d+$/.test(String(args[0])))
      return named('Server {n}', { n: decimal(String(args[0])) })
    if (key === '+{counter} ({n} total)')
      return visit(named('{counter} ({n} total)', { counter: msg('+{0}', args.counter), n: decimal(String(args.n)) }))
    if (key === 'Do {damage}. If you trash a card this way with a printed play or install cost that is an odd number, end the run. ({n} is not odd.)') {
      if (english(m) !== diviner) throw new Blocked('unrecognized subroutine')
      return msg(diviner)
    }
    const slot = amount.exec(key)?.[1]
    if (slot && typeof args[slot] === 'string') return named(key, { [slot]: decimal(args[slot]) })
    let next = args
    for (const [k, child] of Object.entries(args)) {
      if (typeof child !== 'object') continue
      const value = visit(child, m, k)
      if (value === child) continue
      if (next === args) next = { ...args }
      next[k] = value
    }
    return next === args ? m : named(key, next)
  }
  // Rolling windows repeat the same messages across positions and seats.
  // Cache only a transformation of the message itself within this public job.
  const seen = new Map<string, Message | null>()
  return (input: unknown): Message => {
    const key = JSON.stringify(input)
    if (seen.has(key)) return seen.get(key) ?? input as Message
    if (!validMessageData(input)) throw new Blocked('invalid or newer message')
    const result = visit(input)
    if (result !== input && (!validMessageData(result) || english(result) !== english(input) || visit(result) !== result))
      throw new Blocked('unstable message')
    seen.set(key, result === input ? null : result)
    return result
  }
}
