import type { Central, Heist } from './model.ts'

// Public briefing text. Deck composition and the draw live on the server.
export const factionKeys = ['jinteki', 'nbn', 'weyland', 'hb'] as const
export type CorpKey = typeof factionKeys[number]
export type CorpPlan = 'assets' | 'damage' | 'rush' | 'blackout' | 'paywall' | 'demolition' | 'fortress' | 'skunkworks' | 'overwrite' | 'recall' | 'broadcast' | 'seizure' | 'assembly'
export type IceClass = 'barrier' | 'code gate' | 'sentry'
const iceNames = { barrier: 'Barriers', 'code gate': 'Code gates', sentry: 'Sentries' } as const
export const iceName = (type: IceClass) => iceNames[type]
export type Profile = { plan: CorpPlan; ice: IceClass }

// The Relay moves the same three central guards in a cycle. A previous
// R&D report or one revealed guard is enough to predict the other two.
const nextClass: Record<IceClass, IceClass> = {
  barrier: 'code gate', 'code gate': 'sentry', sentry: 'barrier',
}
export function relayGuards(ice: IceClass) {
  const rd = nextClass[ice]
  return { hq: ice, rd, archives: nextClass[rd] }
}

// Private scenario data. A saved match's briefing can advance, so remember
// which reports were known at deal time for deterministic recovery and replay.
export type IntelSetup = {
  profile: Profile
  guards: Record<Central, string | null>
  known: Central[]
}

export const corps: Record<CorpKey, { name: string; identity: string; summary: string; plans: CorpPlan[] }> = {
  jinteki: {
    name: 'Jinteki', identity: 'jinteki_restoring_humanity', plans: ['assets', 'damage', 'rush'],
    summary: 'Jinteki gains 1₡ after its discard phase if Archives contains a facedown card.',
  },
  nbn: {
    name: 'NBN', identity: 'nbn_reality_plus', plans: ['blackout', 'paywall'],
    summary: 'The first tag each turn earns NBN credits or cards.',
  },
  weyland: {
    name: 'Weyland', identity: 'weyland_consortium_built_to_last', plans: ['demolition', 'fortress'],
    summary: 'Weyland gains 2₡ for advancing a card that has no advancement counters.',
  },
  hb: {
    name: 'Haas-Bioroid', identity: 'haas_bioroid_precision_design', plans: ['skunkworks', 'overwrite'],
    summary: 'Haas-Bioroid can recover a card from Archives whenever it scores.',
  },
}

// The faction is the unit for mastery and matchmaking. A division is the
// public identity and its possible plans. Only a breach reveals the actual draw.
export const divisions = {
  ...corps,
  au: {
    identity: 'au_co_the_gold_standard_in_clones', plans: ['damage', 'recall'],
    summary: 'Damage and cards trashed from HQ charge AU Co. It can spend 2 counters to keep two of the top three cards of R&D and trash the other.',
  },
  untaian: {
    identity: 'pt_untaian_lifes_building_blocks', plans: ['rush', 'recall'],
    summary: 'After discard, with at most 3 cards in HQ, PT Untaian can pay 1₡ to advance an unrezzed card.',
  },
  epiphany: {
    identity: 'epiphany_analytica_nations_undivided', plans: ['paywall', 'broadcast'],
    summary: 'Your first steal or trash of a Corp card each turn charges Epiphany. It can spend a click and a counter to install from the top three cards of R&D.',
  },
  synapse: {
    identity: 'synapse_global_faster_than_thought', plans: ['blackout', 'broadcast'],
    summary: 'The first tag removed each turn lets Synapse install a card from HQ for free. Synapse can spend a click to remove a tag and gain 2₡.',
  },
  bangun: {
    identity: 'bangun_when_disaster_strikes', plans: ['fortress', 'seizure'],
    summary: 'Bangun can install agendas faceup. Accessing one while it’s installed deals 2 meat damage and gives you a tag.',
  },
  zwicky: {
    identity: 'the_zwicky_group_invisible_hands', plans: ['demolition', 'seizure'],
    summary: 'The first time each turn an agenda or operation pays the Zwicky Group, it can draw a card.',
  },
  leo: {
    identity: 'leo_construction_labor_solutions', plans: ['skunkworks', 'assembly'],
    summary: 'Once per turn, LEO can trash a rezzed bioroid in or protecting the server you’re running to end the run.',
  },
  thule: {
    identity: 'thule_subsea_safety_below', plans: ['overwrite', 'assembly'],
    summary: 'When you steal an agenda, take 1 core damage unless you spend a click and 2₡.',
  },
} satisfies Record<string, { identity: string; summary: string; plans: CorpPlan[] }>
export type Division = keyof typeof divisions
export const lineups: Record<CorpKey, Division[]> = {
  jinteki: ['jinteki', 'au', 'untaian'],
  nbn: ['nbn', 'epiphany', 'synapse'],
  weyland: ['weyland', 'bangun', 'zwicky'],
  hb: ['hb', 'leo', 'thule'],
}
export const divisionFor = (h: Pick<Heist, 'corp' | 'division'>) => h.division ?? h.corp ?? 'jinteki'
export const opponent = (h: Pick<Heist, 'corp' | 'division'>) => divisions[divisionFor(h)]
export function factionFor(identity?: string) {
  return factionKeys.find(f => lineups[f].some(d => divisions[d].identity === identity))
}

// The Runner learns the opponent only after committing a pin. Warehouse
// announces the two classes at the table without naming either piece of ice.
export function warehouseGuards(edition: number | undefined, identity?: string) {
  const faction = factionFor(identity)
  const swap = (edition ?? 0) >= 15 && (faction === 'nbn' || faction === 'hb')
  return swap ? { hq: 'code gate', rd: 'barrier' } as const : { hq: 'barrier', rd: 'code gate' } as const
}

const legacyPlans = {
  assets: {
    title: 'Clinic network',
    focus: 'Income assets',
    summary: 'Jinteki earns credits from assets. Empty remotes give Flood the Market no advancement counters.',
    identity: 'jinteki_restoring_humanity',
  },
  damage: {
    title: 'Retaliation',
    focus: 'Net damage on agendas',
    summary: 'Sting! and Fujii Asset Retrieval deal net damage when scored or stolen.',
    identity: 'jinteki_restoring_humanity',
  },
  rush: {
    title: 'Accelerated trials',
    focus: 'Fast scoring',
    summary: 'Most agendas need just three advancements. Seamless Launch can add two counters.',
    identity: 'jinteki_restoring_humanity',
  },
} as const

const bosses = {
  jinteki: {
    identity: 'melies_u_only_the_brightest', ready: 'remote1',
    summary: 'Méliès U predicts your first successful central run each turn. A correct prediction recovers a card from Archives.',
  },
  nbn: {
    identity: 'nebula_talent_management_making_stars', ready: 'remote1',
    summary: 'Gemilang Arena earns a click on its first operation each turn. A successful HQ or R&D run flips it back.',
  },
  weyland: {
    identity: 'earth_station_sea_headquarters', ready: 'rd',
    summary: 'Earth Station has one remote. Once ascended, runs there cost 6 extra credits until a successful HQ run.',
  },
  hb: {
    identity: 'mirrormorph_endless_iteration', ready: 'remote1',
    summary: 'After three different actions, Mirrormorph can take a fourth different action for one fewer click.',
  },
} as const

export function bossFor(h: Pick<Heist, 'corp' | 'security' | 'edition'>) {
  if (!h.edition || h.edition < 6 || h.security !== 4) return
  const scoredAgenda = h.edition < 22 ? 'superconducting_hub' : undefined
  return { ...bosses[h.corp ?? 'jinteki'], scoredAgenda }
}

export const corpPlans = {
  assets: { ...legacyPlans.assets,
    summary: 'Flood the Market adds an advancement for each occupied remote protected by ice. A rezzed Magistrate Revontulet adds 3₡ to each steal.' },
  damage: { ...legacyPlans.damage,
    summary: 'Six of nine agendas deal net damage when scored or stolen. Server 1 starts with Phật Gioan Baotixita.' },
  rush: { ...legacyPlans.rush,
    summary: 'Seamless Launch adds two advancements to a card installed on a previous turn. Server 1 starts with La Costa Grid.' },
  recall: {
    identity: corps.jinteki.identity, title: 'Cold storage', focus: 'Scoring from Archives',
    summary: 'Regenesis can score a facedown agenda from Archives if nothing went there that turn. Anoetic Void can end a run by trashing two cards from HQ and paying 2₡.',
  },
  broadcast: {
    identity: corps.nbn.identity, title: 'Prime time', focus: 'Assets and tags',
    summary: 'Every agenda is worth 2 points. Oppo Research can give you 2 tags after a steal or trash. B-1001 spends a tag to stop a run on another server.',
  },
  seizure: {
    identity: corps.weyland.identity, title: 'Repossession', focus: 'Trashing your rig',
    summary: 'Stealing SDS Drone Deployment costs an installed program. Retribution can trash a program or hardware while you’re tagged.',
  },
  assembly: {
    identity: corps.hb.identity, title: 'Assembly line', focus: 'Bioroids and fast installs',
    summary: 'Warm Reception can install a card before the Corp takes its first action. Vovô Ozetti lowers the rez cost of ice protecting its server by 2₡.',
  },
  blackout: {
    identity: corps.nbn.identity, title: 'Blackout', focus: 'Tags and meat damage',
    summary: 'End of the Line and Orbital Superiority can each deal 4 meat damage to a tagged Runner. Server 1 starts with Drago Ivanov.',
  },
  paywall: {
    identity: corps.nbn.identity, title: 'Paywall', focus: 'Steal costs',
    summary: 'Magistrate Revontulet in Server 1 adds 3₡ to each steal while rezzed. Bellona costs a further 5₡ to steal.',
  },
  demolition: {
    identity: corps.weyland.identity, title: 'Demolition', focus: 'Meat damage',
    summary: 'Clearinghouse in Server 1 can deal 1 meat damage per advancement at the start of Weyland’s turn. Hostile Architecture deals 2 the first time each turn you trash an installed Corp card.',
  },
  fortress: {
    identity: corps.weyland.identity, title: 'Fortress', focus: 'Advancing ice',
    summary: 'Cayambe Grid in Server 1 advances ice each turn. Approaching its server costs 2₡ per advanced piece of ice.',
  },
  skunkworks: {
    identity: corps.hb.identity, title: 'Skunkworks', focus: 'Clicks and credit costs',
    summary: 'Manegarm Skunkworks in Server 1 charges 2 clicks or 5₡ on approach. Project Vacheron can delay stolen points for four turns.',
  },
  overwrite: {
    identity: corps.hb.identity, title: 'Memory wipe', focus: 'Core damage',
    summary: 'Djupstad Grid in Server 1 deals core damage when the Corp scores there. Core damage lowers the cost to score Ontological Dependence.',
  },
} as const satisfies Record<CorpPlan, { title: string; focus: string; summary: string; identity: string }>

export function pairedCentrals(h: Heist, plan = h.dossier?.plan) {
  return (h.edition ?? 0) >= 6 && h.security >= 3 && (plan === 'fortress' || plan === 'overwrite')
}

// Older Memory wipe lists substituted Nico Campaign at lower Security.
export function nightmareArchives(h: Heist) {
  const edition = h.edition ?? 0
  return edition >= 22 || (edition >= 6 && h.security >= 3)
}

type PlanLanguage = { t(key: string): string; names(text: string): string }
const original = (text: string) => text

export function planFor(h: Heist, { t, names }: PlanLanguage = { t: original, names: original }) {
  const id = h.dossier?.plan
  if (!id) return
  const boss = bossFor(h)
  if (h.edition === 3 && (id === 'assets' || id === 'damage' || id === 'rush')) return { ...legacyPlans[id], summary: names(t(legacyPlans[id].summary)) }
  const plan = corpPlans[id]
  const identity = boss?.identity ?? (h.division ? opponent(h).identity : plan.identity)
  const threat = id === 'overwrite' && nightmareArchives(h)
    ? 'Nightmare Archive costs 1 core damage or 1 agenda point, even in Archives. Core damage lowers the cost to score Ontological Dependence.'
    : plan.summary
  const guards = pairedCentrals(h) ? t('HQ and R&D start behind matching ice outside the main class.') + ' ' : ''
  return { ...plan, identity, summary: guards + names(t(threat)) }
}

// At III and IV these plans trade HQ ice for Archives protection. Knowing the plan
// reveals the placement. The second report identifies the off-class ice.
export function archiveGuard(h: Heist, profile = h.dossier) {
  if ((h.edition ?? 1) < 5 || h.security < 3 || (profile?.plan !== 'rush' && profile?.plan !== 'damage')) return
  return { ice: profile.ice ? profile.ice === 'barrier' ? 'n_pot' : 'palisade' : undefined }
}
