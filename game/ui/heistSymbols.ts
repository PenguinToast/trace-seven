import type { IconName } from './icons.tsx'
import { centralCredits, probeCredits, probeRefund, type System } from '../heist/systems.ts'

export const systemIcons: Record<System, IconName> = {
  probe: 'search', switchboard: 'hq', index: 'rd', salvage: 'trash', express: 'branch',
  voltage: 'bolt', perimeter: 'target', backup: 'hand',
}
export const shortPower: Record<System, string> = {
  probe: 'Failed probe → +' + probeCredits + '₡ & draw',
  switchboard: `HQ +1 access, +${centralCredits}₡`, index: `R&D +1 access, +${centralCredits}₡`, salvage: 'Trash costs −2₡',
  express: '2 servers → +2₡', voltage: '+2 breaker strength', perimeter: 'Remote +1₡ per ice (max 2)', backup: 'Steal or trash → draw 2',
}
export const shortThreat: Record<System, string> = {
  probe: 'Rez ice → Corp +' + probeRefund + '₡',
  switchboard: 'Miss HQ → Corp +1₡', index: 'Miss R&D → Corp +1₡', salvage: 'Corp +1₡ per occupied remote',
  express: 'Server 1 scores sooner', voltage: '+1 ice strength', perimeter: 'Remote ice +2 strength', backup: 'Steal → 1 net damage',
}
export const levels = ['I', 'II', 'III', 'IV'] as const
