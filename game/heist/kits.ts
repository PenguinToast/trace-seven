import { usesRoster, usesEquipment, type Heist, type RunnerKey } from './model.ts'

import { factionOf, guestGoals, mastery, type Faction } from './roster.ts'
import { network } from './contacts.ts'

export { runnerIds } from './model.ts'
export type Loadout = Pick<Heist, 'edition' | 'signature' | 'loot' | 'focus' | 'gear' | 'runner' | 'sideboard' | 'lender' | 'suppliers' | 'kitCount' | 'guests'> & Partial<Pick<Heist, 'job' | 'stage' | 'attempt'>>

const runnerKit = {
  title: 'Zahya', summary: 'Earn credits on central accesses.', personal: [] as string[], engine: undefined as string | undefined,
  name: 'Smuggler’s kit',
  identity: 'zahya_sadeghi_versatile_smuggler',
  core: {
    sure_gamble: 3, vrcation: 2, clean_getaway: 3, mutual_favor: 2,
    daily_casts: 3, dzmz_optimizer: 1, carmen: 2, unity: 2, cleaver: 2,
  },
  breakers: ['cleaver', 'unity', 'carmen'],
  fallbacks: { boomerang: 3, mayfly: 2 },
  tools: ['dreamnet', 'cacophony', 'k2cp_turbine'],
  defaultGear: ['cleaver', 'unity'],
}
function faction(title: string, name: string, identity: string, summary: string,
  breakers: [string, string, string], personal: string[], engine?: string) {
  const core: Record<string, number> = {
    sure_gamble: 3, clean_getaway: 3, mutual_favor: 2, daily_casts: 3, dzmz_optimizer: 1,
  }
  if (engine) {
    core.clean_getaway--
    core.daily_casts--
    core[engine] = 2
  }
  for (const id of breakers) core[id] = 2
  return { ...runnerKit, core, title, name, identity, summary, breakers, personal, engine, defaultGear: breakers.slice(0, 2) }
}

// The same 30 slots support very different engines. The two copies of the
// personal card stay in the deck through all three pickups and the finale.
const runners = {
  criminal: faction('Zahya', 'Smuggler’s kit', runnerKit.identity,
    'Once a turn, after a run on HQ or R&D, gain 1₡ for each card you accessed.',
    ['makler', 'sang_kancil', 'carmen'], ['pinhole_threading', 'kompromat', 'carpe_diem'], 'penumbral_toolkit'),
  sable: faction('Sable', 'Marked for delivery', 'nyusha_sable_sintashta_symphonic_prodigy',
    'A random central server is your mark each turn. Your first successful run there refunds a click.',
    ['marjanah', 'sang_kancil', 'carmen'], ['backstitching', 'red_team', 'no_free_lunch'], 'carpe_diem'),
  mercury: faction('Mercury', 'Slipstream', 'mercury_chrome_libertador',
    'Once a turn, access an extra card on HQ or R&D if you broke no subroutines during the run.',
    ['makler', 'shibboleth', 'bukhgalter'], ['capybara', 'lucky_charm', 'baklan_bochkin'], 'backstitching'),
  muslihat: faction('MuslihaT', 'Top of the stack', 'muslihat_multifarious_marketeer',
    'Look at your top card each turn. Take it for free if it’s a run event or icebreaker.',
    ['marjanah', 'shibboleth', 'bukhgalter'], ['kompromat', 'carpe_diem', 'blueberry_diesel'], 'pinhole_threading'),
  anarch: faction('Esâ', 'Saboteur’s kit', 'esa_afontov_eco_insurrectionist',
    'The first core damage each turn lets you draw a card and makes the Corp trash two cards from HQ or R&D.',
    ['cleaver', 'buzzsaw', 'boi_tata'], ['marrow', 'finality', 'chastushka', 'ghosttongue'], 'running_hot'),
  loup: faction('Loup', 'Scrap dealer', 'rene_loup_arcemont_party_animal',
    'The first time each turn you trash a card you’re accessing, gain 1₡ and draw a card.',
    ['cleaver', 'buzzsaw', 'boi_tata'], ['demolisher', 'cookbook', 'fermenter'], 'audrey_v2'),
  hoshiko: faction('Hoshiko', 'Night shift', 'hoshiko_shiro_untold_protagonist',
    'End a turn with an access to gain 2₡ and flip. Then draw a card and lose 1₡ each turn until you skip an access.',
    ['cleaver', 'buzzsaw', 'odore'], ['mystic_maemi', 'keiko', 'trickster_taka'], 'fencer_fueno'),
  topan: faction('Topan', 'Crash rig', 'topan_ormas_leader',
    'Once a turn, install a card for 2₡ less and take 1 meat damage. Damage trashes random cards from your hand.',
    ['cleaver', 'buzzsaw', 'boi_tata'], ['moshing', 'gachapon', 'paladin_poemu'], 'strike_fund'),
  shaper: faction('Padma', 'Explorer’s kit', 'captain_padma_isbister_intrepid_explorer',
    'The first run on R&D each turn can add a power counter to a card that already has one.',
    ['pressure_spike', 'unity', 'orca'], ['flux_capacitor', 'dr_nuka_vrolyck', 'daeg_first_net_cat', 'coalescence'], 'devadatta_drone'),
  tao: faction('Tāo', 'Misdirection', 'tao_salonga_telepresence_magician',
    'Whenever either side scores or steals an agenda, you can swap two pieces of installed ice.',
    ['pressure_spike', 'unity', 'echelon'], ['pelangi', 'daeg_first_net_cat', 'the_artist'], 'pantograph'),
  arissana: faction('Arissana', 'Street art', 'arissana_rocha_nahu_street_artist',
    'Once a turn, install a program during a run. Pay its cost. Only trojans stay installed after the run.',
    ['gauss', 'euler', 'echelon'], ['simulchip', 'living_mural', 'stowaway'], 'slap_vandal'),
  lat: faction('Lat', 'Freelance lab', 'lat_ethical_freelancer',
    'At the end of your discard phase, draw a card if your hand and HQ contain the same number of cards.',
    ['gauss', 'unity', 'orca'], ['environmental_testing', 'simulchip', 'telework_contract'], 'self_modifying_code'),
} satisfies Record<RunnerKey, ReturnType<typeof faction>>

// Edition 6 adds one exclusive tactic per Runner, including a Shaper
// splash for Esâ. Keep the previous pool and presets for active heists.
const tacticsByRunner: Partial<Record<RunnerKey, string[]>> = {
  criminal: ['transfer_of_wealth', 'transfer_of_wealth', 'pinhole_threading', 'gourmand', 'gourmand', 'overclock'],
  anarch: ['marrow', 'marrow', 'basilar_synthgland_2kvj', 'gourmand', 'finality', 'steelskin_scarring'],
  shaper: ['illumination', 'illumination', 'gourmand', 'dr_nuka_vrolyck', 'daeg_first_net_cat', 'overclock'],
}

const previousZahya = { ...runners.criminal, engine: undefined, core: {
  sure_gamble: 3, clean_getaway: 3, mutual_favor: 2, daily_casts: 3, dzmz_optimizer: 1, makler: 2, sang_kancil: 2, carmen: 2,
} }
export const runnerKitFor = (id: RunnerKey) => runners[id]
export const runnerFor = (h: Pick<Heist, 'edition' | 'runner'>) =>
  !usesRoster(h) ? runnerKit : (h.edition ?? 0) < 20 && (!h.runner || h.runner === 'criminal') ? previousZahya :
    runnerKitFor(h.runner ?? 'criminal')

// A debrief can earn both a site kit and a mastery kit. Spacing supplies
// two signatures apart introduces at most one new bundle at a time.
const breakerGoal = 8, personalGoal = 10
export const unlocks = [
  { count: 2, reward: 'Pressure preset · Overclock and Creative Commission', cards: ['overclock', 'creative_commission'] },
  { count: 4, reward: 'Deny preset · Gourmand, Azimat and Cacophony', cards: ['gourmand', 'azimat'], tool: 'cacophony' },
  { count: 6, reward: 'Protect preset and K2CP Turbine', cards: ['airbladex_jsrf_ed', 'steelskin_scarring', 'ashen_epilogue'], tool: 'k2cp_turbine' },
  { count: breakerGoal, reward: 'Alternate breakers and Lie Low', cards: ['lie_low'] },
  { count: personalGoal, reward: 'Personal tactics and Runner presets', cards: [] },
  { count: guestGoals.faction, reward: 'One guest card from a mastered teammate', cards: [] },
  { count: guestGoals.all, reward: 'Guest cards from any mastered Runner', cards: [] },
  { count: guestGoals.pair, reward: 'Two different guest cards in your six', cards: [] },
]
export const nextUnlock = (count: number) => unlocks.find(step => step.count > count)
const owned = (h: Loadout) => h.kitCount ?? Infinity
// Historical boards keep the gear and presets they launched with.
const originalStock = (h: Loadout) => (h.edition ?? 0) < 23
const originalBundles = [
  { count: 2, cards: ['overclock', 'gourmand'], tool: 'cacophony' },
  { count: 3, cards: ['airbladex_jsrf_ed', 'steelskin_scarring', 'ashen_epilogue'], tool: 'k2cp_turbine' },
  { count: 4, cards: ['lie_low', 'azimat'] },
  { count: 5, cards: ['creative_commission'] },
]
const stockFor = (h: Loadout) => (originalStock(h) ? originalBundles : unlocks).filter(step => step.count <= owned(h))
export const pinOnly = (h: Loadout) => h.kitCount !== undefined && h.attempt === 1

// Each alternate shares the starter's equipment slot. The first raid still
// introduces just the three starters. Later jobs use the same pool for paid
// spares and free installs, so a card never changes class between screens.
const alternates: Record<string, string> = {
  marjanah: 'curupira', shibboleth: 'cats_cradle', odore: 'num', gauss: 'pressure_spike', echelon: 'orca',
  makler: 'curupira', sang_kancil: 'cats_cradle', boi_tata: 'num', orca: 'echelon',
}
export function alternateFor(h: Loadout, starter: string): string | undefined {
  if (owned(h) < (originalStock(h) ? 4 : breakerGoal) || (h.edition ?? 0) < 15 || (h.job !== 'hq' && (h.stage ?? 1) < 2)) return
  return alternates[starter]
}

export function breakerSlot(h: Loadout, id: string) {
  return runnerFor(h).breakers.find(base => base === id || alternateFor(h, base) === id)
}

export function breakersFor(h: Loadout) {
  return runnerFor(h).breakers.flatMap(base => {
    const alt = alternateFor(h, base)
    return alt ? [base, alt] : [base]
  })
}

const previousEquipment = [...runnerKit.breakers, 'dreamnet', 'azimat', 'k2cp_turbine']
export function equipmentFor(h: Heist) {
  if (h.edition === 3) return previousEquipment
  const tools = stockFor(h).flatMap(step => step.tool ?? [])
  return [...breakersFor(h), 'dreamnet', ...tools]
}

export function validGear(gear: unknown, h: Heist): gear is string[] {
  if (!Array.isArray(gear) || gear.length !== 2) return false
  const allowed = equipmentFor(h)
  // Both tools share the same (undefined) slot, as do two copies of a breaker.
  return gear.every(id => allowed.includes(id)) && breakerSlot(h, gear[0]) !== breakerSlot(h, gear[1])
}

export function gearFor(h: Pick<Heist, 'edition' | 'runner' | 'gear'> & Partial<Pick<Heist, 'job'>>) {
  return usesEquipment(h) && h.job === 'hq' ? h.gear ?? runnerFor(h).defaultGear : []
}

export const bonusProgram = (h: Loadout) =>
  usesRoster(h) && h.runner === 'shaper' && h.job === 'hq' ? 'coalescence' : undefined

export function rigFor(h: Heist) {
  const program = bonusProgram(h)
  return program ? [...gearFor(h), program] : gearFor(h)
}

// The starting signature supplies its two support cards for every job.
// Edition 2 runs can still change the focus to an earned pickup.
export const kits: Record<string, { plan: string; support: [string, string]; tracksCentralRuns?: true }> = {
  docklands_pass: {
    plan: 'The first HQ breach each turn accesses one extra card.',
    support: ['tailgate', 'tread_lightly'],
  },
  wake_implant_v2a_jrj: {
    plan: 'Successful HQ runs charge the implant. Its counters buy up to three extra R&D accesses per breach.',
    support: ['alarm_clock', 'joy_ride'],
  },
  swift: {
    plan: 'The first run event each turn refunds a click. Swift occupies the console slot.',
    support: ['bravado', 'trick_shot'],
  },
  pichacao: {
    plan: 'Passing the ice hosting Pichação can refund a click.',
    support: ['into_the_depths', 'spree'],
  },
  chisel: {
    plan: 'Each encounter weakens the host ice. If it starts an encounter at 0 strength or less, Chisel trashes it.',
    support: ['devil_charm', 'scrounge'],
  },
  tsakhia_bankhar_gantulga: {
    plan: 'During the first encounter on your chosen server, each firing subroutine deals 1 net damage instead.',
    support: ['airbladex_jsrf_ed', 'raindrops_cut_stone'],
  },
  conduit: {
    plan: 'Successful R&D runs build virus counters. Each counter adds an access on Conduit runs.',
    support: ['rigging_up', 'jailbreak'],
  },
  jeitinho: {
    tracksCentralRuns: true,
    plan: 'Successful runs on all three centrals in a turn let you score an installed Jeitinho at turn end. Three copies win.',
    support: ['deep_dive', 's_dobrado'],
  },
  pan_weave: {
    plan: 'Take 1 meat damage on install. Your first successful HQ run each turn drains 1₡ from the Corp and pays it to you.',
    support: ['transfer_of_wealth', 'no_free_lunch'],
  },
  masterwork_v37: {
    plan: 'Draw on your first hardware install each turn. Install hardware as a run begins for 1₡ extra.',
    support: ['lucky_charm', 'maglectric_rapid_748_mod'],
  },
  malandragem: {
    plan: 'Bypass low-strength ice twice, once per turn. At 4 points on either side, remove it to bypass any ice.',
    support: ['capybara', 'lucky_charm'],
  },
  prognostic_q_loop: {
    plan: 'Preview the top two cards on your first run each turn. Once a turn, pay 1₡ to reveal the top card and possibly install it.',
    support: ['blueberry_diesel', 'cezve'],
  },
  stargate: {
    plan: 'Once a turn, run R&D. Instead of breaching, reveal the top three cards and trash one.',
    support: ['chastushka', 'nurse_hanh'],
  },
  carnivore: {
    plan: 'Once a turn, trash two cards from your hand to trash a card you’re accessing.',
    support: ['moshing', 'steelskin_scarring'],
  },
  the_twinning: {
    plan: 'Spending credits from installed cards builds counters. Spend up to two per breach for extra HQ or R&D accesses.',
    support: ['mystic_maemi', 'trickster_taka'],
  },
  bling: {
    plan: 'Each install that costs you no credits opens another card from your stack to use before discard ends.',
    support: ['gachapon', 'the_wizards_chest'],
  },
  endurance: {
    plan: 'Your first successful run each turn recharges the ship. Spend two counters to break up to two subroutines.',
    support: ['stoneship_chart_room', 'rigging_up'],
  },
  sipa: {
    plan: 'Once a turn, fully break and pass the outermost ice to swap it with another piece of installed ice.',
    support: ['pelangi', 'into_the_depths'],
  },
  muse: {
    plan: 'Find and install a program from your hand, deck or discard pile. Trojans go on ice. Other programs stay on Muse.',
    support: ['simulchip', 'spree'],
  },
  world_tree: {
    plan: 'On your first successful run each turn, trade an installed card for one of its type from your stack and save 3₡.',
    support: ['stowaway', 'stoneship_chart_room'],
  },
}

const previousJeitinho: typeof kits[string] = {
  plan: 'Successful runs on all three centrals in a turn let you score a Jeitinho. Three copies win.',
  support: ['s_dobrado', 'dreamnet'],
}
// One common support keeps a pickup recognizable. The other slot belongs
// to the Runner’s faction, both as loot and when starting a later heist.
const supportByKit: Record<string, Record<Faction, string>> = {
  docklands_pass: { criminal: 'tread_lightly', anarch: 'fermenter', shaper: 'stoneship_chart_room' },
  wake_implant_v2a_jrj: { criminal: 'cezve', anarch: 'wildcat_strike', shaper: 'joy_ride' },
  swift: { criminal: 'concerto', anarch: 'katorga_breakout', shaper: 'trick_shot' },
  pichacao: { criminal: 'tranquilizer', anarch: 'monkeywrench', shaper: 'spree' },
  chisel: { criminal: 'poison_vial', anarch: 'scrounge', shaper: 'pelangi' },
  tsakhia_bankhar_gantulga: { criminal: 'no_free_lunch', anarch: 'raindrops_cut_stone', shaper: 'hippocampic_mechanocytes' },
  conduit: { criminal: 'blueberry_diesel', anarch: 'leech', shaper: 'rigging_up' },
  jeitinho: { criminal: 's_dobrado', anarch: 'the_wizards_chest', shaper: 'stowaway' },
}
export const factionSupport = (id: string, f: Faction) => supportByKit[id]?.[f]
export function kitFor(h: Pick<Heist, 'edition' | 'runner'>, id: string): typeof kits[string] {
  if (id === 'jeitinho' && (h.edition ?? 0) < 6) return previousJeitinho
  const kit = kits[id]
  const local = factionSupport(id, factionOf(h.runner ?? 'criminal'))
  if ((h.edition ?? 0) < 20 || !local) return kit
  return { ...kit, support: [id === 'conduit' ? 'jailbreak' : kit.support[0], local] }
}

const tactics = ['airbladex_jsrf_ed', 'steelskin_scarring', 'ashen_epilogue', 'azimat', 'gourmand',
  'overclock', 'creative_commission', 'lie_low', 'vrcation']

export function personalFor(h: Loadout) {
  const { engine, personal } = runnerFor(h)
  const extra = (h.edition ?? 0) >= 20 && !pinOnly(h) && engine ? [engine] : []
  if (owned(h) < (originalStock(h) ? 5 : personalGoal)) return extra.length ? [...extra, personal[0]] : []
  if ((h.edition ?? 0) < 6) return personal
  const special = (tacticsByRunner[h.runner ?? 'criminal'] ?? []).filter(id => !tactics.includes(id))
  return [...new Set([...extra, ...special, ...personal])]
}

// A single paid breaker can ride in the six after the introductory Warehouse.
// It may match a free install if the Runner changes gear between jobs.
export const spareBreakers = (h: Loadout) =>
  pinOnly(h) && h.stage === 1 ? [] :
  (h.edition ?? 0) >= 14 ||
    ((h.edition ?? 0) >= 12 && (h.stage ?? 1) > 1 && !(h.edition === 12 && h.attempt === 1 && h.stage === 2))
    ? breakersFor(h) : []

function localPool(h: Loadout) {
  const stock = h.kitCount === undefined ? tactics :
    ['vrcation', ...stockFor(h).flatMap(step => step.cards)]
  return [...new Set([...[h.signature, ...h.loot].flatMap(id => kitFor(h, id).support),
    ...(h.lender ? [network[h.lender].card] : []), ...(h.suppliers ?? []).map(id => network[id].stock),
    ...personalFor(h), ...stock, ...spareBreakers(h)])]
}

// If another source already supplies an engine (e.g. Sable's Carpe Diem
// in Zahya's tactics), keep its normal copy limit and leave the guest free.
export function guestCards(h: Loadout, local?: string[]) {
  if (!h.guests?.length || owned(h) < guestGoals.faction) return []
  const known = local ?? localPool(h)
  const runner = h.runner ?? 'criminal'
  return h.guests.flatMap(id => {
    if (id === runner || (owned(h) < guestGoals.all && factionOf(id) !== factionOf(runner))) return []
    const card = runnerKitFor(id).engine!
    return known.includes(card) ? [] : [{ id, card }]
  })
}

export const guestLimit = (h: Loadout) => owned(h) >= guestGoals.pair ? 2 : 1
export function poolFor(h: Loadout) {
  const local = localPool(h)
  return [...local, ...guestCards(h, local).map(g => g.card)]
}

export type ChoiceGain =
  | { from: 'loot'; kit: string; cards: string[] }
  | { from: 'breakers' | 'alternates'; cards: string[] }

// Attribute each new choice once. A support (e.g. AirbladeX) may already
// be available as a tactic, and breaker access is independent of winning.
export function choiceGains(before: Loadout, after: Loadout): ChoiceGain[] {
  const known = new Set(poolFor(before))
  const gains: ChoiceGain[] = []
  for (const kit of after.loot) {
    const cards = kitFor(after, kit).support.filter(id => !known.has(id))
    if (cards.length) gains.push({ from: 'loot', kit, cards })
    for (const id of cards) known.add(id)
  }
  const native = runnerFor(after).breakers
  const newSpares = spareBreakers(after).filter(id => !known.has(id))
  for (const from of ['breakers', 'alternates'] as const) {
    const cards = newSpares.filter(id => native.includes(id) === (from === 'breakers'))
    if (cards.length) gains.push({ from, cards })
  }
  return gains
}

// Leave room for the copies supplied at headquarters.
const sideboardBreakers = new Set([...Object.values(runners).flatMap(kit => kit.breakers), ...Object.values(alternates)])
const contactStock = new Set<string>(Object.values(network).map(n => n.stock))
// The personal card already has two copies in the fixed deck. The third
// can take a sideboard slot so it can also be pinned for the opening hand.
export const sideboardLimit = (id: string, h: Loadout) =>
  sideboardBreakers.has(id) || contactStock.has(id) || id === runnerFor(h).engine || guestCards(h).some(g => g.card === id) ? 1 :
  ['dreamnet', 'coalescence', 'vrcation'].includes(id) ? 2 : 3

export function validSideboard(ids: unknown, h: Loadout): ids is string[] {
  if (!usesRoster(h) || !Array.isArray(ids) || ids.length !== 6) return false
  const pool = poolFor(h)
  if (pinOnly(h)) {
    if (!pool.includes(ids[0])) return false
    const allowed = openerFor(h, ids[0])
    return ids.every((id, i) => id === allowed[i])
  }
  if (ids.filter(id => sideboardBreakers.has(id)).length > 1) return false
  const guests = guestCards(h)
  if (ids.filter(id => guests.some(g => g.card === id)).length > guestLimit(h)) return false
  return ids.every(id => pool.includes(id) && ids.filter(other => other === id).length <= sideboardLimit(id, h))
}

const pairs = (ids: string[]) => ids.flatMap(id => [id, id])

// Opt-in templates use the ordinary legal pool. Between jobs a saved board
// stays intact until the player explicitly asks for the new opener.
export function loanPreset(h: Loadout) {
  const preset = loanRecipe(h)
  if (!preset || !h.lender) return
  if (validSideboard(preset.cards, h)) return preset
  // Early contracts can predate a tactic in the full loan preset.
  return { cards: openerFor(h, network[h.lender].card), plan: 'The loan starts in hand alongside your signature.' }
}

function loanRecipe(h: Loadout) {
  if (!h.lender) return
  const loan = network[h.lender].card
  const zahya = h.runner === 'criminal' || !h.runner
  const lab = h.job === 'lab'
  const finale = h.job === 'hq'
  switch (h.lender) {
    case 'technician': {
      const pichacao = h.signature === 'pichacao' || h.loot.includes('pichacao')
      return {
        cards: [loan, loan, 'overclock', pichacao ? 'into_the_depths' : 'creative_commission',
          pichacao ? 'into_the_depths' : 'overclock', 'vrcation'],
        plan: lab ? 'Window installs a card and starts a run in one click. The install still costs credits.'
          : 'Window installs a program or hardware and starts a run. It can derez a piece of ice.',
      }
    }
    case 'journalist': {
      const extra = zahya ? 'transfer_of_wealth' : 'azimat'
      return {
        cards: finale ? [loan, 'azimat', 'gourmand', 'gourmand', extra, 'overclock']
          : ['overclock', loan, 'azimat', 'gourmand', extra, 'overclock'],
        plan: finale
          ? 'The first Corp card trashed each turn charges the Badge. Its counters draw cards or clear tags.'
          : 'This preset opens with Overclock during raids and with the Badge in the finale.',
      }
    }
    case 'courier':
      return {
        cards: [loan, zahya ? 'carpe_diem' : 'creative_commission', 'overclock', 'overclock', 'creative_commission', 'vrcation'],
        plan: 'The first successful run on your mark each turn grants an HQ breach, or an extra access if HQ is marked.',
      }
    case 'dockworker': {
      if (h.job === 'relay') {
        // A timed Relay rarely leaves a spare click to cash out the console.
        // Prefer a run event from the starter or first pickup when available.
        const pool = poolFor(h)
        const event = ['s_dobrado', 'into_the_depths', 'bravado', 'tread_lightly', 'jailbreak']
          .find(id => pool.includes(id)) ?? 'overclock'
        return {
          cards: [event, loan, 'overclock', 'creative_commission', 'gourmand', 'vrcation'],
          plan: 'This preset opens with a run event at Relay and with Pennyshaver in the finale.',
        }
      }
      return {
        cards: [loan, 'overclock', 'overclock', 'creative_commission', 'gourmand', 'vrcation'],
        plan: 'Pennyshaver banks credits on successful runs. Collecting them costs a click.',
      }
    }
    case 'fence':
      return {
        cards: [loan, loan, 'lie_low', 'steelskin_scarring', 'steelskin_scarring', 'overclock'],
        plan: 'Eye for an Eye trades a tag for an extra HQ access. Steelskin draws two cards when trashed from your grip.',
      }
  }
}

export function presets(h: Loadout) {
  const support = [...kitFor(h, h.signature).support]
  // The standard kit opens raids with a bypass and the finale with Deep Dive.
  // A manually pinned sideboard always takes precedence over the preset.
  if (h.job !== 'hq' && support[0] === 'deep_dive') support.reverse()
  return {
    signature: pairs([...support, 'vrcation']),
    faction: (h.edition ?? 0) >= 6 ? [...(tacticsByRunner[h.runner ?? 'criminal'] ?? pairs(runnerFor(h).personal))]
      : h.runner === 'anarch' ? ['marrow', 'finality', 'finality', 'chastushka', 'chastushka', 'ghosttongue']
      : pairs(runnerFor(h).personal.slice(0, 3)),
    protection: ['airbladex_jsrf_ed', 'airbladex_jsrf_ed', 'airbladex_jsrf_ed',
      'steelskin_scarring', 'steelskin_scarring', 'ashen_epilogue'],
    denial: ['gourmand', 'gourmand', 'gourmand', 'overclock', 'overclock', 'overclock'],
    pressure: pairs(['overclock', 'creative_commission', 'vrcation']),
  }
}
export const sideboardFor = (h: Loadout) => h.sideboard ?? presets(h).signature

// Preserve the opening hand and edits wherever possible. Only copies that
// lose their lender need replacing. Each vacant slot leaves at least one
// copy of the six-card signature preset unused.
export function changeLender(h: Loadout, lender: Loadout['lender']) {
  if (!h.lender || h.lender === lender || !h.sideboard) return h.sideboard
  const loan = network[h.lender].card
  if (!h.sideboard.includes(loan) || poolFor({ ...h, lender }).includes(loan)) return h.sideboard
  const spare = presets(h).signature
  for (const card of h.sideboard) {
    const index = spare.indexOf(card)
    if (index >= 0) spare.splice(index, 1)
  }
  return h.sideboard.map(card => card === loan ? spare.shift()! : card)
}

export function startWith(list: string[], id: string) {
  const at = list.indexOf(id)
  if (at <= 0) return list
  return [id, ...list.slice(0, at), ...list.slice(at + 1)]
}

// During the first heist only the pin is editable. Rebuild from the same
// kit on each selection so cycling pins cannot change the other five slots.
export function openerFor(h: Loadout, id: string) {
  const base = presets(h).signature
  if (base.includes(id)) return startWith(base, id)
  return [id, ...base.slice(1)]
}

export function availablePresets(h: Loadout) {
  return Object.entries(presets(h)).filter(([, ids]) => validSideboard(ids, h))
}

// A quick swap replaces the current spare or the current pin, leaving
// the other five untouched. The full editor can replace any other copy.
export function pinSpare(h: Loadout, id: string) {
  const list = sideboardFor(h)
  const spares = spareBreakers(h)
  if (!spares.includes(id)) return list
  if (pinOnly(h)) return openerFor(h, id)
  const at = Math.max(0, list.findIndex(card => spares.includes(card)))
  return [id, ...list.slice(0, at), ...list.slice(at + 1)]
}

// A borrowed mastery card is a singleton. The player can guarantee it
// with the lead or leave it in the stack alongside the retained event.
export const trialKeeps = ['side_hustle', 'verbal_plasticity', 'sure_gamble']
export function kitCards(h: Loadout): Record<string, number> {
  const { signature, loot, focus = signature } = h
  const gear = gearFor(h)
  const kit = runnerFor(h)
  const [first, second] = kitFor(h, focus).support
  const cards: Record<string, number> = {
    ...kit.core,
    ...(!usesRoster(h) && { [first]: 2, [second]: 2 }),
    [signature]: 2, [loot[0] ?? 'side_hustle']: 2, [loot[1] ?? 'verbal_plasticity']: 2,
  }
  // Keep the stack at 30 without displacing earlier loot, faction cards
  // or a pinned support card. Both events are in every Runner's core.
  if (loot[2]) {
    cards.sure_gamble--
    cards.clean_getaway--
    cards[loot[2]] = 2
  }
  if ((h.edition ?? 0) >= 23) loot.forEach((id, i) => {
    if (!Object.values(mastery).includes(id)) return
    cards[id] = 1
    const kept = trialKeeps[i]
    cards[kept] = (cards[kept] ?? 0) + 1
  })
  // All three copies are necessary for the alternate victory, even as loot.
  if (cards.jeitinho) {
    cards.daily_casts--
    cards.jeitinho++
  }
  // Exchange the borrowed prep rig and tutors for two installed tools,
  // temporary answers to other ice and an extra draw or income card.
  if (gear.length) {
    for (const id of kit.breakers) delete cards[id]
    delete cards.mutual_favor
    const extra = bonusProgram(h) ?? 'vrcation'
    cards[extra] = (cards[extra] ?? 0) + 1
    for (const id of gear) cards[id] = (cards[id] ?? 0) + 1
    Object.assign(cards, kit.fallbacks)
  }
  // Apply the sideboard after selecting the installed rig so a paid spare survives.
  // Only slot 0 affects the opening grip. Never let slot order steer the shuffle.
  if (usesRoster(h)) for (const id of [...sideboardFor(h)].sort()) cards[id] = (cards[id] ?? 0) + 1
  return cards
}
