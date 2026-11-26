import { cards } from '../../catalog.ts'
import { newEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { parseLog } from './logText.ts'

export type DamageHit = {
  type: 'net' | 'meat' | 'core'
  amount: number
  source?: string
  lost: string[]
  lethal: boolean
}

// A resolved hit logs its random trashes in order before any reactions.
// The cards may have moved again by the time the next board is visible.
function gripLosses(lines: string[], start: number, amount: number) {
  const lost: string[] = []
  for (let i = start; i < start + amount && lines[i]?.startsWith('Trashed '); i++) {
    const card = parseLog(lines[i]).parts.find(p => p.kind === 'card')
    if (card?.id && cards[card.id].side === 'runner') lost.push(card.text)
  }
  return lost
}

export function damageEvents(previous: View, current: View): DamageHit[] {
  if (previous.side !== current.side) return []
  const lines = newEvents(previous, current)
  const fatal = current.flatline?.kind === 'damage' ? current.flatline : undefined
  const hits: DamageHit[] = []
  for (const [i, line] of lines.entries()) {
    const match = /^Runner suffers (\d+) (net|meat|core) damage(?: · (.+))?$/.exec(line)
    if (!match || Number(match[1]) === 0) continue
    const amount = Number(match[1])
    const type = match[2] as DamageHit['type']
    // A lethal hit goes straight to the win record without trashing the grip.
    // Only this seat's flatline metadata may supply a source missing from the log.
    const lethal = i === lines.length - 2 && fatal?.amount === amount && fatal.type === type
    const source = match[3] ?? (lethal && fatal?.source ? cards[fatal.source]?.title : undefined)
    hits.push({ type, amount, source, lethal, lost: lethal ? [] : gripLosses(lines, i + 1, amount) })
  }
  return hits
}
