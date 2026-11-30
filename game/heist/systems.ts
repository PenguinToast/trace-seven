export const expressCredits = 2
export const perimeterCredits = 2
export const backupCards = 2
export const salvageDiscount = 2
export const probeCredits = 5
export const probeRefund = 1

export const systems = {
  switchboard: {
    name: 'Switchboard',
    boon: 'Access 1 extra card on your first HQ breach each turn.',
    threat: 'End a turn without breaching HQ and the Corp gains 1 credit.',
  },
  index: {
    name: 'Index',
    boon: 'Access 1 extra card on your first R&D breach each turn.',
    threat: 'End a turn without breaching R&D and the Corp gains 1 credit.',
  },
  voltage: {
    name: 'Voltage',
    boon: 'Your icebreakers get +2 strength.',
    threat: 'All ice gets +1 strength.',
  },
  salvage: {
    name: 'Salvage',
    boon: `Pay ${salvageDiscount} fewer credits to trash accessed cards.`,
    threat: 'At the end of your turn, the Corp gains 1 credit per remote with cards in its root.',
  },
  express: {
    name: 'Express',
    boon: `Once a turn, gain ${expressCredits} credits when you breach 2 different servers.`,
    threat: 'Agendas in Server 1 need 1 less advancement to score.',
  },
  perimeter: {
    name: 'Perimeter',
    boon: `Get ${perimeterCredits} credits to use during your first run on a remote each turn.`,
    threat: 'Ice protecting remotes gets +2 strength.',
  },
  backup: {
    name: 'Backup',
    boon: `Draw ${backupCards} cards the first time each turn you steal or trash a Corp card.`,
    threat: 'Take 1 net damage on your first agenda steal each turn.',
  },
  probe: {
    name: 'Ghost Probe',
    boon: `With your patched breaker installed, gain ${probeCredits} credits and draw 1 card after an unsuccessful run where the Corp rezzed ice. Once per turn.`,
    threat: `The Corp gains ${probeRefund} credit the first time each turn it rezzes ice during a run.`,
  },
} as const
export type System = keyof typeof systems
export const systemIds = Object.keys(systems) as System[]

export type Control = { runner: System[]; corp: System[] }
export function control(h: import('./model.ts').Heist): Control {
  const active: Control = { runner: [], corp: [] }
  for (const site of h.sites ?? []) {
    if (site.result === 'stolen') {
      if (!site.audit) active.runner.push(site.system)
    }
    else if (h.job === 'hq' && site.result !== 'off') active.corp.push(site.system)
  }
  return active
}
