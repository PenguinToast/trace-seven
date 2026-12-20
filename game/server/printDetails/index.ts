import type { Card } from '../../catalog.ts'
import { identityBadge } from './identityBadge.ts'
import { runnerBadge } from './runnerBadge.ts'
import { corpBadge } from './corpBadge.ts'
import { printTrack } from './printTrack.ts'
import { corpRails } from './corpRails.ts'
import { corpNumbers } from './corpNumbers.ts'
import { runnerRails } from './runnerRails.ts'

export function frameLines(c: Card, code: string) {
  if (code >= '26000') return ''
  if (c.side === 'runner') return runnerRails(c, code)
  const ink = corpNumbers(c, code)
  return corpRails(c, code) + (ink ? '<g opacity=".86">' + ink + '</g>' : '')
}

// Print-specific geometry in the text plates' viewBox. The champion
// promos with full-bleed art have neither the standard frame nor its crop.
export function printDetails(c: Card, code: string) {
  if (code >= '26000') return ''
  const emblem = c.type === 'identity' ? identityBadge(c, code)
    : c.side === 'runner' ? runnerBadge(c, code) : corpBadge(c, code)
  if (!emblem && !c.faction.startsWith('neutral_')) throw Error('Missing faction emblem: ' + code)
  // Carry the scan's ink variation through the metal, clear enamel
  // and lights. The old contours and new outlines share the same trim.
  const track = printTrack(c, code)
  return (track ? '<g opacity=".84">' + track + '</g>' : '') +
    (emblem ? '<g opacity=".9">' + emblem + '</g>' : '')
}
