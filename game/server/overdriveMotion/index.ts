import type { System } from '../../heist/systems.ts'
import { city } from './city.ts'
import { energy } from './energy.ts'
import { people } from './people.ts'
import { signals } from './signals.ts'
import { crop, motionDefs } from './motion.ts'

function layers(system: System) {
  switch (system) {
    case 'salvage': case 'perimeter': case 'express': return city(system)
    case 'voltage': case 'slipstream': case 'probe': return energy(system)
    case 'haven': case 'capacitor': case 'crosslink': case 'afterimage': return signals(system)
    default: return people(system)
  }
}

// The frame, lettering, costs and rules always paint above the moving art.
export function illustration(system: System) {
  return motionDefs + crop('illustration', 'M0 0H600V488H0Z', layers(system))
}
