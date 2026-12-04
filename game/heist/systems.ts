import { headquartersSites } from './routes.ts'

export const centralCredits = 2
export const expressCredits = 2
export const perimeterCredits = (ice: number) => Math.min(2, ice)
export const backupCards = 2
export const salvageDiscount = 2
export const probeCredits = 5
export const probeRefund = 2
export const slipstreamCredits = 4
export const slipstreamPayout = 2
export const workbenchCredits = 2
export const capacitorCredits = 3
export const capacitorLimit = 2
export const havenCredits = 2
export const havenCards = 5
export const afterimageAccess = 2

export const systems = {
  switchboard: {
    name: 'Switchboard',
    boon: `On your first HQ breach each turn, gain ${centralCredits} credits and access 1 extra card.`,
    threat: 'End a turn without breaching HQ and the Corp gains 1 credit.',
  },
  index: {
    name: 'Index',
    boon: `On your first R&D breach each turn, gain ${centralCredits} credits and access 1 extra card.`,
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
    boon: 'On your first run each turn on a protected remote, get 1 credit per ice (max 2) for that run.',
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
    threat: `The Corp gains ${probeRefund} credits the first time each turn it rezzes ice during a run.`,
  },
  slipstream: {
    name: 'Slipstream',
    boon: `The first time each turn you make a run with a run event, gain ${slipstreamCredits} credits.`,
    threat: `If the Runner ends their turn without a successful run, the Corp gains ${slipstreamPayout} credits.`,
  },
  workbench: {
    name: 'Workbench',
    boon: `The first time you install a program each turn, gain ${workbenchCredits} credits and draw 1 card.`,
    threat: `The first time the Runner installs a card each turn, the Corp gains ${workbenchCredits} credits.`,
  },
  haven: {
    name: 'Haven',
    boon: `Your maximum hand size is increased by 2. End your turn with at least ${havenCards} cards in your grip to gain ${havenCredits} credits.`,
    threat: `If the Runner ends their turn with fewer than 3 cards in their grip, the Corp gains ${havenCredits} credits.`,
  },
  capacitor: {
    name: 'Capacitor',
    boon: `The first time each turn you start a run with ${capacitorLimit} credits or fewer in your pool, get ${capacitorCredits} credits for that run.`,
    threat: 'The Corp pays 1 credit less to rez each piece of ice.',
  },
  crosslink: {
    name: 'Crosslink',
    boon: 'On your first Archives breach each turn, gain 1 click and 1 credit.',
    threat: 'End a turn without breaching Archives and the Corp gains 2 credits.',
  },
  afterimage: {
    name: 'Afterimage',
    boon: `On your second breach of HQ or your second breach of R&D, gain 2 credits and access ${afterimageAccess} extra cards. Once per turn.`,
    threat: 'When the Runner starts their second run each turn, the Corp gains 3 credits.',
  },
} as const
export type System = keyof typeof systems
export const systemIds = Object.keys(systems) as System[]
const introduced: Partial<Record<System, number>> = { haven: 3, probe: 5, capacitor: 5, crosslink: 8, afterimage: 12 }
export const legacySystemIds = systemIds.slice(0, 10)
export const systemPool = (attempt: number) => systemIds.filter(id => attempt >= (introduced[id] ?? 1))

export type Control = { runner: System[]; corp: System[] }
export function control(h: import('./model.ts').Heist): Control {
  const active: Control = { runner: [], corp: [] }
  for (const site of headquartersSites(h)) {
    if (site.result === 'stolen') {
      if (!site.audit) active.runner.push(site.system)
    }
    else if (h.job === 'hq' && site.result !== 'off') active.corp.push(site.system)
  }
  return active
}
