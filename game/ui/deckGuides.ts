import { cardName, cards } from '../catalog.ts'
import { catalogKey, msg, type Message } from '../engine/messageFormat.ts'
import { sparring } from '../lists.ts'
import reboot from '../data/rebootGuides.json' with { type: 'json' }

type Guide = {
  strategy?: Message
  opening?: string
  watch: string | Message
  counter?: string
  source?: { author: string; url: string }
}

// Slots are design IDs. Tips can mention cards outside the list, including
// an opponent's Reboot edition or a directive installed during setup.
function tip(key: string): Message {
  const message = msg(catalogKey(key))
  for (const [, id] of key.matchAll(/\{(\w+)\}/g)) {
    message.args ??= {}
    message.args[id] = cardName(cards[id])
  }
  return message
}

// Keep guide data on the published preset, separate from deck copies,
// match requests and the faction sparring sets.
export const deckGuides: Record<string, Guide | undefined> = Object.assign(Object.create(null), sparring)
for (const [id, { plan, watch, author, url }] of Object.entries(reboot))
  deckGuides[id] = { strategy: tip(plan), watch: tip(watch), source: { author, url } }
