import { cards } from '../catalog.ts'
import { validMessage } from './legacyMessages.ts'
import { namedCard } from './logMessages.ts'
import { cardName, joinMessages, msg, named, type Message } from './messages.ts'
import { winLabels } from '../outcomes.ts'

// Frozen titles from the public puzzle catalog. A title in another field
// can be a card, a player label, or an unrelated sentence.
const puzzleTitles = new Set([
  'Chain of Title', 'Change of Address', 'Closing Bell', 'Cover Charge', 'Express Delivery',
  'Fresh Coat', 'Grand Opening', 'Impulse Control', 'Leapfrog', 'Low Tide', 'Margin Call',
  'Open Pit', 'Paid Overtime', 'Pocket Change', 'Pressure Test', 'Replacement Cost', 'Seed Money',
])
const results = new Set<string>(Object.values(winLabels))
const scoutingPlans = new Set(['Blackout', 'Memory wipe', 'Skunkworks'])

function resultLabel(text: string) {
  if (results.has(text)) return text === winLabels.superdeep_borehole ? cardName(text) : msg(text)
}

function literal(value: Message | number | string | undefined) {
  if (!value || typeof value !== 'object') return
  if (!value.args) return value.key
  if (value.key === '@legacy' && typeof value.args[0] === 'string') return value.args[0]
}

export function historicalLogTemplate(node: Message, parent?: Message, slot?: string): Message | undefined {
  const first = node.args?.[0]
  if (typeof first !== 'object' || first?.key !== '@legacy') return
  if (node.key === '{0} points' && first.args?.[0] === 'Agenda') return msg(winLabels.points)
  if (node.key === '{0} card' && first.args?.[0] === 'a facedown') return msg('a facedown card')
  if (node.key === '{0} from {1}' && slot === '1' && parent?.key === '@join' &&
      parent.args?.separator === ' · ' && literal(parent.args[0]) === 'Puzzle' &&
      first.args?.[0] === 'Third' && literal(node.args?.[1]) === 'the Top') return msg('Third from the Top')
}

export function historicalLogPhrase(text: string, parent?: Message, slot?: string): Message | undefined {
  if (!parent) {
    // Both historical gain helpers logged the printed source first and
    // always wrote "credits", even for one. Keep that English spelling.
    const gain = /^(.+) · gain (0|[1-9]\d*) credits$/.exec(text)
    if (gain && gain[0] === text && namedCard(gain[1])) {
      const amount = gain[2]
      const phrase = amount === '1' ? msg('gain 1 credits')
        : named('gain {credits}', { credits: named('{n} credits', { n: amount }) })
      return joinMessages([cardName(gain[1]), phrase])
    }
    return resultLabel(text)
  }
  if (parent.key !== '@join' || parent.args?.separator !== ' · ') return
  const first = parent.args[0]
  if (typeof first !== 'object' || !first) return
  if (slot === '0' && text === 'Puzzle') return msg(text)
  if (slot === '1' && literal(first) === 'Puzzle' && puzzleTitles.has(text)) return msg(text)
  if (slot === '1' &&
      (first.key === 'Corp wins' || first.key === 'Runner wins' || (first.key === '{0} wins' &&
        ['Corp', 'Runner'].includes(literal(first.args?.[0]) ?? '')))) return resultLabel(text)
  if (slot === '1' && first.key === 'Scouted {server}') {
    const server = literal(first.args?.server)
    if ((server === 'HQ' && scoutingPlans.has(text)) || (server === 'R&D' && text === 'Main ice')) return msg(text)
  }
  if (slot === '1' && (text === 'Psi bids match' || text === 'Psi bids differ')) return msg(text)
  // The fired ice was already shown to this seat. The replacement's
  // public label followed its name: "<ice> · Bankhar · 1 net damage instead."
  if (slot === '1' && text === 'Bankhar' && first.key === '@card' &&
      typeof first.args?.[0] === 'string' && validMessage(parent.args[2], '1 net damage instead.')) {
    const id = namedCard(first.args[0])?.id
    if (id && cards[id].type === 'ice') return cardName(text)
  }
  if (slot === '0') {
    if (text === 'Mark' || text === 'Faceup' || text === 'Runner swaps ice') return msg(text)
    if (text === 'Bankhar') return cardName(text)
  }
}
