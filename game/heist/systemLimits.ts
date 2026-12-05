import { turnLimit } from '../engine/turnLimits.ts'
import type { Definition, Game } from '../engine/api.ts'
import type { Side } from '../types.ts'
import type { SystemPrinting } from './physical.ts'
import type { System } from './systems.ts'

// A raid prize describes the future hardware. Only the actual hardware
// or finale upgrade has a live limit, using the same flag as the raid HUD.
const labels: Record<Side, Partial<Record<System, string>>> = {
  runner: {
    switchboard: 'HQ breach bonus', index: 'R&D breach bonus', crosslink: 'Archives breach bonus',
    perimeter: 'Remote run credits', backup: 'Bonus draw', probe: 'Unsuccessful run bonus',
    express: 'Two-server bonus', slipstream: 'Run event credits', workbench: 'Program install bonus',
    capacitor: 'Run credits', afterimage: 'Repeat breach bonus',
  },
  corp: {
    backup: 'Net damage', probe: 'Ice rez refund', workbench: 'Runner install bonus', afterimage: 'Second run bonus',
  },
}

export function systemSpent(g: Game, side: Side, key: System) {
  return side === 'corp' && key === 'backup' ? !!g.flags.steal : !!g.flags['system:' + key]
}

export function systemDefinition({ card, form, system }: SystemPrinting): Definition {
  if (form !== 'hardware' && form !== 'upgrade') return {}
  const label = labels[card.side][system]
  return label ? { turnLimits: [turnLimit(label, g => systemSpent(g, card.side, system))] } : {}
}
