import { cardAlias, joinMessages, msg, named, type Message } from './messages.ts'
import { historicalLogPhrase, historicalLogTemplate } from './replayLogPhrases.ts'
import { namedCard } from './logMessages.ts'
import { historicalAction, legacyText } from './historicalActions.ts'
import { historicalCardCaption } from './legacyCardCaptions.ts'

// Public names used for Heist prizes, installed systems and their effects.
const systemTitles = new Set(['Express', 'Index', 'Perimeter', 'Switchboard', 'Voltage', 'Workbench'])
const systemActions = new Set(['Access · {0}', 'Access {0}', 'Advance {0}', 'Score {0}', 'Steal {0}', 'Trashed {0}'])
const captions = new Set([
  'Mulligan', 'expires immediately', 'Pass if unchanged', 'Psi game', 'Matching bids',
  'Different bids', 'Choose cards to trash', 'Free memory', 'Choose the effect', 'Choose the next card to access',
])

// Before the credit symbol was introduced, priced actions used " · 2 cr".
function historicalPrice(text: string) {
  const price = /^(0|[1-9]\d*|X) cr$/.exec(text)
  if (price) return msg('{0} cr', price[1])
}

function reviewedPhrase(text: string, context: 'caption' | 'log', parent?: Message, slot?: string) {
  const standalone = !parent || parent.key === '@join'
  if (systemTitles.has(text) && (standalone || (slot === '0' && systemActions.has(parent.key))
    || (slot === 'card' && (parent.key === 'Corp scores {card}' || parent.key === 'Runner steals {card}'))))
    return cardAlias(text)
  if (context === 'log') return historicalLogPhrase(text, parent, slot)
  if (parent?.key === 'Play {0}' && slot === '0') {
    const priced = /^(.+) (\d+)₡$/.exec(text)
    if (priced && namedCard(priced[1]))
      return joinMessages([cardAlias(priced[1]), msg('{0}₡', priced[2])], ' ')
  }
  if (standalone && captions.has(text)) return msg(text)
  if (standalone && /^\d+$/.test(text)) return msg('{0}', text)
  if (standalone && /^#\d+$/.test(text)) return msg('#{0}', text.slice(1))
  if (parent?.key === '@join' && text === 'Threat 3') return msg('Threat {0}', 3)
  if (standalone && text === 'Add a virus to Conduit?') return named('Add a virus to {card}?', { card: cardAlias('Conduit') })
  if (parent?.key === '@join' && text === 'earn 3 cr') return msg('earn {0} cr', 3)
  if (standalone || (parent?.key === 'Break {0} · {1}' && slot === '1')) return historicalPrice(text)
}

function historicalCaptionTemplate(node: Message) {
  const first = legacyText(node.args?.[0]), cost = node.args?.[1]
  if (node.key === '@join' && node.args?.separator === ' · ' && first === 'Threat 3' && typeof cost === 'object' &&
      cost?.key === 'Remove {0}') {
    const detail = cost.args?.[0], answer = node.args[2]
    if (legacyText(detail) === 'virus counters (none on the board)?' &&
        typeof answer === 'object' && answer?.key === 'No' && !answer.args && Object.keys(node.args).length === 4)
      return joinMessages([msg('Threat 3 · {0}?', msg('Remove virus counters (none on the board)')), answer])
  }
  if (node.key === 'Run {0}' && first === 'a new central') return msg('Run a new central')
  if (node.key === 'Trash {0}') {
    if (first === 'which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.')
      return msg('Trash which type? Icebreakers are safe. The Runner can pay 3₡ per card to save it.')
    if (first?.startsWith('· ')) {
      const price = historicalPrice(first.slice(2))
      if (price) return joinMessages([msg('Trash'), price])
    }
  }
  if (first === 'any number') {
    if (node.key === 'Break {0} · {1}₡' && (typeof cost === 'string' || typeof cost === 'number'))
      return joinMessages([msg('Break any number'), msg('{0}₡', cost)])
    if (node.key === 'Break {0} · {1}' && typeof cost === 'object') {
      const price = cost?.key === '{0} cr' ? cost : historicalPrice(legacyText(cost) ?? '')
      if (price) return joinMessages([msg('Break any number'), price])
    }
  }
}

// Inspect display messages only. A literal argument can contain a player's
// name even if it happens to spell a card title or a word used by the game.
export function mappedReplayMessage(message: Message, context: 'caption' | 'log'): Message {
  function visit(node: Message, depth: number, parent?: Message, slot?: string): Message {
    if (!node || depth > 24) return node
    const caption = historicalCardCaption(node)
    if (caption) return visit(caption, depth, parent, slot)
    if (!node.args) return node
    if (node.key === '@legacy') {
      const text = node.args[0]
      return typeof text === 'string' ? reviewedPhrase(text, context, parent, slot) ?? node : node
    }
    if (node.key === '@card') return node
    const template = context === 'log' ? historicalLogTemplate(node, parent, slot) :
      historicalCaptionTemplate(node) ?? historicalAction(node)
    // A rewritten clause can still share an earlier, independent menu choice.
    if (template) return visit(template, depth, parent, slot)
    let args = node.args
    for (const [name, value] of Object.entries(node.args)) {
      if (!value || typeof value !== 'object') continue
      const mapped = visit(value, depth + 1, node, name)
      if (mapped === value) continue
      if (args === node.args) args = { ...args }
      args[name] = mapped
    }
    return args === node.args ? node : { ...node, args }
  }
  return visit(message, 0)
}
