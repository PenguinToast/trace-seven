import type { Card } from '../../catalog.ts'
import { identityReminder } from '../table/identityReminders.ts'
import { corpRoles } from './corpRoles.ts'
import { iceRole } from './iceRoles.ts'
import { runnerRoles } from './runnerRoles.ts'

export function cardRole(card: Card): string | undefined {
  if (card.type === 'identity') return identityReminder(card)?.wide
  return iceRole(card) ?? (card.side === 'corp' ? corpRoles : runnerRoles)[card.id]
}
