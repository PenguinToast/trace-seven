import type { Central, Heist } from './model.ts'

// Public briefing text. Deck composition and the draw live on the server.
export type CorpKey = 'jinteki' | 'nbn' | 'weyland' | 'hb'
export type CorpPlan = 'assets' | 'damage' | 'rush' | 'blackout' | 'paywall' | 'demolition' | 'fortress' | 'skunkworks' | 'overwrite'
export type IceClass = 'barrier' | 'code gate' | 'sentry'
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
    summary: 'Scout for income assets, agendas that deal net damage or a race to score.',
  },
  nbn: {
    name: 'NBN', identity: 'nbn_reality_plus', plans: ['blackout', 'paywall'],
    summary: 'The first tag each turn earns NBN credits or cards. Find out if you need to protect your grip or your credits.',
  },
  weyland: {
    name: 'Weyland', identity: 'weyland_consortium_built_to_last', plans: ['demolition', 'fortress'],
    summary: 'Weyland gets paid to advance cards. Watch for meat damage or ice that gets stronger over time.',
  },
  hb: {
    name: 'Haas-Bioroid', identity: 'haas_bioroid_precision_design', plans: ['skunkworks', 'overwrite'],
    summary: 'Haas-Bioroid can reuse a card from Archives whenever it scores. Expect to lose clicks or risk core damage.',
  },
}

// The Runner learns the opponent only after committing a pin. Warehouse
// announces the two classes at the table without naming either piece of ice.
export function warehouseGuards(edition: number | undefined, identity?: string) {
  const swap = (edition ?? 0) >= 15 && (identity === corps.nbn.identity || identity === corps.hb.identity)
  return swap ? { hq: 'code gate', rd: 'barrier' } as const : { hq: 'barrier', rd: 'code gate' } as const
}

const legacyPlans = {
  assets: {
    title: 'Clinic network',
    counterplay: 'Trash income assets',
    summary: 'Jinteki earns credits from assets. Trash them, starting with Public Health Portal in Server 1. Empty remotes give Flood the Market no advancement counters.',
    identity: 'jinteki_restoring_humanity',
  },
  damage: {
    title: 'Retaliation',
    counterplay: 'Keep a full grip',
    summary: 'Sting! and Fujii Asset Retrieval do net damage when scored or stolen. Keep a full grip and trash Phật Gioan Baotixita in Server 1 to stop the extra damage.',
    identity: 'jinteki_restoring_humanity',
  },
  rush: {
    title: 'Accelerated trials',
    counterplay: 'Check new installs',
    summary: 'Most agendas need just three advancements. Trash La Costa Grid in Server 1 and check new installs before Seamless Launch adds two counters.',
    identity: 'jinteki_restoring_humanity',
  },
}

const bosses = {
  jinteki: {
    identity: 'melies_u_only_the_brightest', ready: 'remote1',
    summary: 'Méliès U predicts your first successful central run each turn. Vary your target to keep it from recovering a card from Archives.',
  },
  nbn: {
    identity: 'nebula_talent_management_making_stars', ready: 'remote1',
    summary: 'When Nebula flips to Gemilang Arena, its first operation each turn earns a click. Make a successful HQ or R&D run to flip it back.',
  },
  weyland: {
    identity: 'earth_station_sea_headquarters', ready: 'rd',
    summary: 'Earth Station has just one remote. When it ascends, a run on that remote costs 6 extra credits. Make a successful HQ run to lift the surcharge.',
  },
  hb: {
    identity: 'mirrormorph_endless_iteration', ready: 'remote1',
    summary: 'After three different actions, Mirrormorph can take a fourth different action for one fewer click. Check new installs before it can score.',
  },
} as const

export function bossFor(h: Pick<Heist, 'corp' | 'security' | 'edition'>) {
  return (h.edition ?? 0) >= 6 && h.security === 4 ? bosses[h.corp ?? 'jinteki'] : undefined
}

export const corpPlans: Record<CorpPlan, { title: string; counterplay: string; summary: string; identity: string }> = {
  assets: { ...legacyPlans.assets,
    counterplay: 'Trash income assets. Save credits for steals.',
    summary: 'Empty protected remotes to weaken Flood the Market. A rezzed Magistrate Revontulet adds 3 credits to each steal. Trash it before raiding Archives for agendas sent there by Cacophony.' },
  damage: { ...legacyPlans.damage,
    counterplay: 'Keep a full grip. Six agendas deal net damage.',
    summary: 'Keep a full grip. Six of nine agendas deal net damage when scored or stolen. Trash the executive in Server 1 and watch for Spin Doctor rescuing agendas from Archives.' },
  rush: { ...legacyPlans.rush,
    counterplay: 'Check new installs before the Corp scores.',
    summary: 'Jinteki funds fast scores with operations. La Costa Grid is its only trashable card. Challenge Server 1 early and check new installs before Seamless Launch adds two counters.' },
  blackout: {
    identity: corps.nbn.identity, title: 'Blackout', counterplay: 'Clear tags before turn end to avoid meat damage.',
    summary: 'Clear tags before ending your turn. End of the Line and Orbital Superiority can each deal 4 meat damage if you’re tagged. Trash Drago Ivanov in Server 1 before he can tag you on NBN’s turn.',
  },
  paywall: {
    identity: corps.nbn.identity, title: 'Paywall', counterplay: 'Save credits to steal agendas.',
    summary: 'Trash Magistrate Revontulet in Server 1 to lift the 3-credit cost on every steal. Bellona still costs 5. Backroom Machinations can turn a tag into a point for NBN.',
  },
  demolition: {
    identity: corps.weyland.identity, title: 'Demolition', counterplay: 'Trash Clearinghouse before its damage builds.',
    summary: 'Clearinghouse in Server 1 can deal 1 meat damage per counter at the start of Weyland’s turn. Keep cards in your grip when trashing it. Hostile Architecture can hit you for 2.',
  },
  fortress: {
    identity: corps.weyland.identity, title: 'Fortress', counterplay: 'Run early, before the ice gets stronger.',
    summary: 'Trash Cayambe Grid in Server 1 early. It adds a counter to a piece of ice each turn and charges 2 credits per advanced piece of ice when you approach the server.',
  },
  skunkworks: {
    identity: corps.hb.identity, title: 'Skunkworks', counterplay: 'Save 2 clicks or 5₡ for Server 1.',
    summary: 'Save 2 clicks or 5 credits after passing the ice to get past Manegarm Skunkworks in Server 1. Steal Project Vacheron from Archives to get its 3 points without waiting four turns.',
  },
  overwrite: {
    identity: corps.hb.identity, title: 'Memory wipe', counterplay: 'Run centrals to avoid core damage traps.',
    summary: 'Djupstad Grid in Server 1 deals core damage on scores there. An advanced card could be Cerebral Overwriter. Raid centrals to avoid that trap. Core damage makes Ontological Dependence easier to score.',
  },
}

export function pairedCentrals(h: Heist, plan = h.dossier?.plan) {
  return (h.edition ?? 0) >= 6 && h.security >= 3 && (plan === 'fortress' || plan === 'overwrite')
}

export function planFor(h: Heist) {
  const id = h.dossier?.plan
  if (!id) return
  const boss = bossFor(h)
  if (h.edition === 3 && (id === 'assets' || id === 'damage' || id === 'rush')) return legacyPlans[id]
  const plan = corpPlans[id]
  const identity = boss?.identity ?? plan.identity
  if (pairedCentrals(h)) {
    const threat = id === 'overwrite'
      ? 'Even in Archives, Nightmare Archive costs you 1 core damage or 1 agenda point. Core damage makes Ontological Dependence easier to score. Beware an advanced Cerebral Overwriter.'
      : plan.summary
    return { ...plan, identity, counterplay: id === 'overwrite' ? 'Cover both centrals with a second breaker. Watch for core damage.' : 'Bring a second breaker for HQ and R&D.',
      summary: 'HQ and R&D start behind matching ice outside the main class. A second breaker can cover both. ' + threat }
  }
  return { ...plan, identity }
}

// At III and IV these plans trade HQ ice for Archives protection. Knowing the plan
// reveals the placement. The second report identifies the off-class ice.
export function archiveGuard(h: Heist, profile = h.dossier) {
  if ((h.edition ?? 1) < 5 || h.security < 3 || (profile?.plan !== 'rush' && profile?.plan !== 'damage')) return
  return { ice: profile.ice ? profile.ice === 'barrier' ? 'n_pot' : 'palisade' : undefined }
}
