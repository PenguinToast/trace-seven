import type { Card } from '../../catalog.ts'
import { identityBadge } from './identityBadge.ts'
import { identityStats } from './identityStats.ts'
import { runnerBadge, runnerStamp } from './runnerBadge.ts'
import { corpBadge, corpStamp } from './corpBadge.ts'
import { printTrack } from './printTrack.ts'
import { corpRails } from './corpRails.ts'
import { corpCircuit } from './corpCircuit.ts'
import { corpNumbers } from './corpNumbers.ts'
import { runnerRails, runnerCircuit } from './runnerRails.ts'
import { trashCost } from './trashCost.ts'
import { artCredits } from './artCredits.ts'
import { legalCredits } from './legalCredits.ts'

// These fine marks cross the edge of the printed text area. Draw them
// after the clean paper is in place, always underneath the lettering.
export function paperDetails(c: Card, code: string) {
  if (code >= '26000') return ''
  return c.side === 'runner' ? runnerStamp(c, code) + runnerCircuit(c, code) : corpStamp(c, code)
}

// Ordinary faces keep some scan texture. A changed number or socket
// must cover the source ink completely.
function numericInk(c: Card, ink: string, opacity: string) {
  if (!ink || c.designer === 'reboot') return ink
  return '<g opacity="' + opacity + '">' + ink + '</g>'
}

export function frameLines(c: Card, code: string) {
  if (code >= '26000') return ''
  if (c.side === 'runner') return runnerRails(c, code)
  return corpCircuit(c, code) + corpRails(c, code) + numericInk(c, corpNumbers(c, code), '.86')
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
  return legalCredits(c, code) + artCredits(c, code) + identityStats(c, code) + trashCost(c, code) +
    numericInk(c, printTrack(c, code), '.92') +
    (emblem ? '<g opacity=".97">' + emblem + '</g>' : '')
}
