import type { Card } from '../../catalog.ts'
import { corpEmblem } from './corpBadge.ts'
import { runnerIcon } from './runnerBadge.ts'

// Identity emblems sit on the nameplate. Use the crop of the face,
// including the independently scanned reverse of SYNC.
export function identityBadge(c: Card, code: string): string {
  if (c.type !== 'identity' || code >= '26000') return ''
  const early = code < '06061' || code === '09001/1'
  const scale = early ? .986 : 1
  if (c.side === 'runner') {
    if (c.faction === 'adam') return runnerIcon(c.faction, 275.5, 15.9)
    if (c.faction === 'apex') return runnerIcon(c.faction, 272, 18.2, 1.02)
    if (c.faction === 'sunny_lebeau') return runnerIcon(c.faction, 275.8, 16.8)
    const anarch = c.faction === 'anarch'
    const x = anarch ? 277.8 : c.faction === 'criminal' ? 275.4 : 275.9
    const y = anarch ? 16.4 : 17.2
    return runnerIcon(c.faction, early ? x - .4 : x, early ? y + 4.2 : y,
      anarch ? 1.05 * scale : scale, 'identity')
  }

  const mark = corpEmblem(c.faction)
  if (!mark) return ''
  const origin = code === '06021' ? '31.2 30.8' : early ? '31.8 31.4' : '28.9 27.3'
  // The HB nameplate carries a larger emblem than Corp play cards.
  const size = c.faction === 'haas_bioroid' ? 'translate(.2 .5) scale(1.15)'
    : c.faction === 'weyland_consortium' ? 'translate(0 1)' : ''
  return '<g transform="translate(' + origin + ') scale(' + scale + ') ' + size + '">' + mark + '</g>'
}
