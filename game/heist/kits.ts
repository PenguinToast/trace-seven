import { usesRoster, usesEquipment, type Heist, type RunnerKey } from './model.ts'

import { network } from './contacts.ts'

export { runnerIds } from './model.ts'
export type Loadout = Pick<Heist, 'edition' | 'signature' | 'loot' | 'focus' | 'gear' | 'runner' | 'sideboard' | 'lender' | 'suppliers' | 'kitCount'> & Partial<Pick<Heist, 'job' | 'stage' | 'attempt'>>

const runnerKit = {
  title: 'Zahya', summary: 'Get paid for breaching centrals.', personal: [] as string[],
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
  return { ...runnerKit, core, title, name, identity, summary, breakers, personal, defaultGear: breakers.slice(0, 2) }
}

const runners = {
  criminal: faction('Zahya', 'Smuggler’s kit', runnerKit.identity,
    'Earn credits on HQ or R&D once per turn. Chain run events to cut through code gates with Sang Kancil.',
    ['makler', 'sang_kancil', 'carmen'], ['pinhole_threading', 'kompromat', 'carpe_diem']),
  anarch: faction('Esâ', 'Saboteur’s kit', 'esa_afontov_eco_insurrectionist',
    'Take core damage with Running Hot to gain clicks, draw and sabotage. Raid Archives for discarded agendas.',
    ['cleaver', 'buzzsaw', 'boi_tata'], ['marrow', 'finality', 'chastushka', 'ghosttongue'], 'running_hot'),
  shaper: faction('Padma', 'Explorer’s kit', 'captain_padma_isbister_intrepid_explorer',
    'Run R&D to recharge Devadatta Drone for extra accesses. Keep a counter on your tools to recharge them.',
    ['pressure_spike', 'unity', 'orca'], ['flux_capacitor', 'dr_nuka_vrolyck', 'daeg_first_net_cat', 'coalescence'], 'devadatta_drone'),
} satisfies Record<RunnerKey, ReturnType<typeof faction>>

// Edition 6 adds one exclusive tactic per Runner, including a Shaper
// splash for Esâ. Keep the previous pool and presets for active heists.
const tacticsByRunner = {
  criminal: ['transfer_of_wealth', 'transfer_of_wealth', 'pinhole_threading', 'gourmand', 'gourmand', 'overclock'],
  anarch: ['marrow', 'marrow', 'basilar_synthgland_2kvj', 'gourmand', 'finality', 'steelskin_scarring'],
  shaper: ['illumination', 'illumination', 'gourmand', 'dr_nuka_vrolyck', 'daeg_first_net_cat', 'overclock'],
}

export const runnerFor = (h: Pick<Heist, 'edition' | 'runner'>) =>
  usesRoster(h) ? runners[h.runner ?? 'criminal'] : runnerKit

// Count distinct signatures kept at debrief. Losing a heist can still
// advance the pool. A raid pickup only contributes its two support cards.
export const unlocks = [
  { count: 2, reward: 'Overclock, Gourmand and Cacophony', cards: ['overclock', 'gourmand'], tool: 'cacophony' },
  { count: 3, reward: 'Protect preset and K2CP Turbine', cards: ['airbladex_jsrf_ed', 'steelskin_scarring', 'ashen_epilogue'], tool: 'k2cp_turbine' },
  { count: 4, reward: 'Alternate breakers, Lie Low and Azimat', cards: ['lie_low', 'azimat'] },
  { count: 5, reward: 'Runner tactics and the Pressure preset', cards: ['creative_commission'] },
]
export const nextUnlock = (count: number) => unlocks.find(step => step.count > count)
const owned = (h: Loadout) => h.kitCount ?? Infinity
export const pinOnly = (h: Loadout) => h.kitCount !== undefined && h.attempt === 1

// Each alternate shares the starter's equipment slot. The first raid still
// introduces just the three starters. Later jobs use the same pool for paid
// spares and free installs, so a card never changes class between screens.
const alternates: Record<string, string> = {
  makler: 'curupira', sang_kancil: 'cats_cradle', boi_tata: 'num', orca: 'echelon',
}
export function alternateFor(h: Loadout, starter: string): string | undefined {
  if (owned(h) < 4 || (h.edition ?? 0) < 15 || (h.job !== 'hq' && (h.stage ?? 1) < 2)) return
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
  const tools = unlocks.filter(step => step.count <= owned(h) && step.tool).map(step => step.tool!)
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

// The starting signature supplies its two support cards for all three jobs.
// Edition 2 runs can still change the focus to an earned pickup.
export const kits: Record<string, { plan: string; support: [string, string] }> = {
  docklands_pass: {
    plan: 'Breach HQ every turn for an extra card. If the Corp piles ice on HQ, Tailgate gets cheaper and lets you see two more.',
    support: ['tailgate', 'tread_lightly'],
  },
  wake_implant_v2a_jrj: {
    plan: 'Use Alarm Clock to charge the implant with successful runs on HQ. Spend up to three counters for that many extra cards on R&D.',
    support: ['alarm_clock', 'joy_ride'],
  },
  swift: {
    plan: 'Get a click back on your first run event each turn. Lead with Bravado for credits or Trick Shot to hit R&D and a remote.',
    support: ['bravado', 'trick_shot'],
  },
  pichacao: {
    plan: 'Put Pichação on ice you can pass cheaply to get your click back. Run through it with Into the Depths to install another breaker.',
    support: ['into_the_depths', 'spree'],
  },
  chisel: {
    plan: 'Keep encountering the same ice to wear it down. Resolve Devil Charm before Chisel to trash even strong ice on the first encounter.',
    support: ['devil_charm', 'scrounge'],
  },
  tsakhia_bankhar_gantulga: {
    plan: 'Choose a server at turn start. On the first ice you encounter there, let “End the run” do 1 net damage instead and use AirbladeX to prevent it.',
    support: ['airbladex_jsrf_ed', 'raindrops_cut_stone'],
  },
  conduit: {
    plan: 'Install Conduit for 1 credit with Rigging Up. Run from it repeatedly to dig deeper into R&D before the Corp purges the virus counters.',
    support: ['rigging_up', 'jailbreak'],
  },
  jeitinho: {
    plan: 'Run HQ, R&D and Archives successfully in one turn. Spend a spare click on Deep Dive to choose from eight cards of R&D. At turn end, score your installed Jeitinho. Three copies win.',
    support: ['deep_dive', 's_dobrado'],
  },
}

const previousJeitinho: typeof kits[string] = {
  plan: 'Make successful runs on all three centrals in one turn to score Jeitinho. Score all three copies to win, using S-Dobrado to slip past ice.',
  support: ['s_dobrado', 'dreamnet'],
}
export const kitFor = (h: Pick<Heist, 'edition'>, id: string) =>
  id === 'jeitinho' && (h.edition ?? 0) < 6 ? previousJeitinho : kits[id]

const tactics = ['airbladex_jsrf_ed', 'steelskin_scarring', 'ashen_epilogue', 'azimat', 'gourmand',
  'overclock', 'creative_commission', 'lie_low', 'vrcation']

export function personalFor(h: Loadout) {
  if (owned(h) < 5) return []
  const cards = runnerFor(h).personal
  if ((h.edition ?? 0) < 6) return cards
  const special = tacticsByRunner[h.runner ?? 'criminal'].filter(id => !tactics.includes(id))
  return [...new Set([...special, ...cards])]
}

// A single paid breaker can ride in the six after the introductory Warehouse.
// It may match a free install if the Runner changes gear between jobs.
export const spareBreakers = (h: Loadout) =>
  pinOnly(h) && h.stage === 1 ? [] :
  (h.edition ?? 0) >= 14 ||
    ((h.edition ?? 0) >= 12 && (h.stage ?? 1) > 1 && !(h.edition === 12 && h.attempt === 1 && h.stage === 2))
    ? breakersFor(h) : []

export function poolFor(h: Loadout) {
  const stock = h.kitCount === undefined ? tactics :
    ['vrcation', ...unlocks.filter(step => step.count <= owned(h)).flatMap(step => step.cards)]
  return [...new Set([...[h.signature, ...h.loot].flatMap(id => kitFor(h, id).support),
    ...(h.lender ? [network[h.lender].card] : []), ...(h.suppliers ?? []).map(id => network[id].stock),
    ...personalFor(h), ...stock, ...spareBreakers(h)])]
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
export const sideboardLimit = (id: string) => sideboardBreakers.has(id) || contactStock.has(id) ? 1 :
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
  return ids.every(id => pool.includes(id) && ids.filter(other => other === id).length <= sideboardLimit(id))
}

const pairs = (ids: string[]) => ids.flatMap(id => [id, id])

// Opt-in templates use the ordinary legal pool. Between jobs a saved board
// stays intact until the player explicitly asks for the new opener.
export function loanPreset(h: Loadout) {
  const preset = loanRecipe(h)
  if (!preset || !h.lender) return
  if (validSideboard(preset.cards, h)) return preset
  // Early contracts can predate a tactic in the full loan preset.
  return { cards: openerFor(h, network[h.lender].card), plan: 'Pin the loan with your signature’s support cards.' }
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
        plan: lab ? 'Find your decoder with Mutual Favor. Window installs it and runs R&D in one click. Pay the install cost.'
          : 'Window installs a program or hardware as you run. Derez a guard to make the Corp pay again if it wants to stop you now.',
      }
    }
    case 'journalist': {
      const extra = zahya ? 'transfer_of_wealth' : 'azimat'
      return {
        cards: finale ? [loan, 'azimat', 'gourmand', 'gourmand', extra, 'overclock']
          : ['overclock', loan, 'azimat', 'gourmand', extra, 'overclock'],
        plan: finale
          ? 'Install the Badge before trashing assets. Use Azimat or Gourmand to clear a remote, then draw or remove a tag next turn.'
          : 'Open with Overclock to get through ice. Load this set again at Headquarters to start with the Badge against assets.',
      }
    }
    case 'courier':
      return {
        cards: [loan, zahya ? 'carpe_diem' : 'creative_commission', 'overclock', 'overclock', 'creative_commission', 'vrcation'],
        plan: 'Install Virtuoso before turn two. Run the mark to reach HQ from Archives or R&D, or gain an extra access if HQ is marked.',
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
          plan: 'Lead with a run event and save a click for Archives. Reapply at Headquarters to start with Pennyshaver.',
        }
      }
      return {
        cards: [loan, 'overclock', 'overclock', 'creative_commission', 'gourmand', 'vrcation'],
        plan: 'Install Pennyshaver, then chain cheap runs. Cash out once to fund a harder server. Leave a click to collect.',
      }
    }
    case 'fence':
      return {
        cards: [loan, loan, 'lie_low', 'steelskin_scarring', 'steelskin_scarring', 'overclock'],
        plan: 'Run HQ with Eye for an Eye for an extra access and a tag. Trash Steelskin from your grip on access to trash a Corp card and draw two.',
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
    faction: (h.edition ?? 0) >= 6 ? [...tacticsByRunner[h.runner ?? 'criminal']]
      : h.runner === 'anarch' ? ['marrow', 'finality', 'finality', 'chastushka', 'chastushka', 'ghosttongue']
      : pairs(runnerFor(h).personal.slice(0, 3)),
    protection: ['airbladex_jsrf_ed', 'airbladex_jsrf_ed', 'airbladex_jsrf_ed',
      'steelskin_scarring', 'steelskin_scarring', 'ashen_epilogue'],
    denial: ['gourmand', 'gourmand', 'gourmand', 'overclock', 'overclock', 'overclock'],
    pressure: pairs(['overclock', 'creative_commission', 'vrcation']),
  }
}
export const sideboardFor = (h: Loadout) => h.sideboard ?? presets(h).signature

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
