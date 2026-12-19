import { cardAlias, msg, named, type Message } from './messages.ts'
import cardCaptions from '../data/legacyCardCaptions.json' with { type: 'json' }

// These exact, authored templates disclosed a name in the key itself. Move
// only that name into a slot. Never inspect supplied arguments or infer a
// hidden design from the board, even if a string happens to match a title.
const captionNames = new Map(Object.entries(cardCaptions))
export function historicalCardCaption({ key, args }: Message) {
  if (key === 'Add a virus counter to Conduit? Each counter adds 1 access when you use Conduit to run R&D.') {
    const source = cardAlias('Conduit')
    return msg('Add a virus counter to {0}? Each counter adds {1} access when you use {2} to run R&D.', source, 1, source)
  }
  const name = captionNames.get(key)
  if (!name) return
  const card = cardAlias(name)
  if (key === name) return card
  // Log templates have named roles. Menu captions use positional slots.
  const slot = key.includes('{credits}') || key === 'Corp scores Switchboard' || key === 'Index returned to the grip'
    ? 'card' : key.includes('{0}') ? 1 : 0
  return named(key.replace(name, '{' + slot + '}'), { ...args, [slot]: card })
}
