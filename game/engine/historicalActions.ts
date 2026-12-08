import { namedCard } from './logMessages.ts'
import { cardAlias, creditMessage, joinMessages, msg, type Message } from './messages.ts'

type Slot = Message | string | number
const oldCard = msg('{0} card', 'a')
const chooseGain = msg('gain {0}', 'then draw')
const gripCost = 'trash 2 cards from grip to trash this card'
const lastCounter = 'Spending the last counter removes Malandragem from the game.'
const prevent = 'Prevent 1 net damage for 3 credits and a power counter?'

// The older caption reader split these authored clauses at words such as
// "from" and "card". Match its actual tree, including the legacy leaves.
const clauses: [Message, Message][] = [
  [msg('{0} from {1}', msg('{0} cards', 'trash 2'), msg('{0} card', 'grip to trash this')), msg(gripCost)],
  [msg('{0} from {1}', 'Spending the last counter removes Malandragem', 'the game.'), msg(lastCounter)],
  [msg('Prevent {0}', '1 net damage for 3 credits and a power counter?'), msg(prevent)],
  [msg('Draw {0} before your mandatory draw?', oldCard), msg('Draw {0} before your mandatory draw?', msg('a card'))],
]
for (const zone of ['HQ', 'Archives']) {
  clauses.push([msg('Shuffle {0}', msg('{0} from {1}', oldCard, zone + ' into R&D?')),
    msg(zone === 'HQ' ? 'Shuffle a card from HQ into R&D?' : 'Shuffle a card from Archives into R&D?')])
}
const byKey = new Map<string, typeof clauses>()
for (const clause of clauses) {
  const key = clause[0].key
  if (!byKey.has(key)) byKey.set(key, [])
  byKey.get(key)!.push(clause)
}

function matches(value: Slot | undefined, pattern: Slot): boolean {
  // Strings in a pattern stand only for marked historical leaves. A
  // literal string with the same spelling might be player-provided.
  if (typeof pattern === 'string') return legacyText(value) === pattern
  if (typeof pattern !== 'object' || typeof value !== 'object' || !value) return value === pattern
  if (value.key !== pattern.key) return false
  if (!pattern.args || !value.args) return pattern.args === value.args
  return Object.keys(value.args).length === Object.keys(pattern.args).length &&
    Object.entries(pattern.args).every(([key, child]) => matches(value.args![key], child))
}

export function legacyText(value?: Slot) {
  if (typeof value === 'object' && value?.key === '@legacy' && typeof value.args?.[0] === 'string') return value.args[0]
}

// These are the three authored paidTrap titles and prices in that ruleset.
const trapPrices = new Map([['Behold!', '4'], ['Byte!', '4'], ['Cerebral Overwriter', '3']])

export function historicalAction(node: Message): Message | undefined {
  if (!node.args) return
  const first = node.args[0], second = node.args[1]
  switch (node.key) {
    case 'Access {0} of {1}': {
      const head = legacyText(first), tail = legacyText(second)
      if (!head?.startsWith('· ') || !tail) return
      const title = head.slice(2) + ' of ' + tail
      if (namedCard(title)) return msg('Access · {0}', cardAlias(title))
      return
    }
    case 'Pay {0} credits to {1}?': {
      const target = legacyText(second)
      if (!target?.startsWith('trigger ')) return
      const title = target.slice('trigger '.length)
      if (typeof first === 'string' && trapPrices.get(title) === first)
        return msg('Pay {0} to trigger {1}?', creditMessage(Number(first)), cardAlias(title))
      return
    }
    case '{0} net damage': {
      const amount = /^Resolve ([1-9]\d{0,2})$/.exec(legacyText(first) ?? '')?.[1]
      if (amount) return msg('Resolve {0}', msg('{0} net damage', amount))
      return
    }
    case '@join': {
      if (node.args.separator !== ' · ') return
      // The choose prompt can precede the exact two option clauses.
      const last = Object.keys(node.args).length - 2
      if (last < 1 || legacyText(node.args[last - 1]) !== 'Both') return
      const ending = node.args[last]
      const order = matches(ending, chooseGain) ? msg('Both · gain then draw')
        : legacyText(ending) === 'draw then gain' ? msg('Both · draw then gain') : undefined
      if (!order) return
      const prefix: Message[] = []
      for (let i = 0; i < last - 1; i++) {
        const item = node.args[i]
        if (!item || typeof item !== 'object') return
        prefix.push(item)
      }
      return joinMessages([...prefix, order])
    }
    default:
      const matched = byKey.get(node.key)?.find(([before]) => matches(node, before))
      return matched && structuredClone(matched[1])
  }
}
