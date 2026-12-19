import { cards } from '../catalog.ts'
import { assetTriggers } from '../registry.ts'

// Printed rules are useful for rough estimates of cards without a specific
// tactic. Compute these once, separately from the effects available on the
// current board. Never use wording to infer a legal option, price or target.
function estimate(pool: 'corp' | 'runner' | 'asset' | 'upgrade', words: RegExp) {
  const ids = new Set<string>()
  for (const c of Object.values(cards))
    if ((c.side === pool || c.type === pool) && words.test(c.text)) ids.add(c.id)
  return ids
}

export const corpTraits = {
  sustainedAssets: new Set([...assetTriggers.turnStart, 'regolith_mining_license']),
  swarmAssets: new Set([...assetTriggers.turnStart, ...assetTriggers.rez]),
  fastAdvance: new Set([
    'big_deal', 'nanomanagement', 'the_holo_man', 'touch_ups',
    'vladisibirsk_city_grid', 'biotic_labor', 'sansan_city_grid', 'calibration_testing',
    'astroscript_pilot_program', 'trick_of_light', 'psychographics', 'shipment_from_tennin', 'audacity',
  ]),
  tagPayoff: new Set([
    'scorched_earth', 'closed_accounts', 'boom', 'high_profile_target', 'psychographics', 'traffic_accident',
    'backroom_machinations', 'bigger_picture', 'end_of_the_line', 'greasing_the_palm', 'hypoxia',
    'ip_enforcement', 'predictive_planogram', 'retribution', 'shipment_from_vladisibirsk',
    'trust_operation', 'unleash',
  ]),
  damage: estimate('corp', /\bdo (?:\d+|X) (?:net|meat|core) damage/i),
  netDamage: estimate('corp', /\bnet damage\b/i),
  income: estimate('corp', /(?<!Runner )\bgain \d+\[credit\]/i),
  // Favor trashing threats over cutting off incremental value.
  priorityAssets: estimate('asset', /damage|cannot|may install|advanc|\[click\]|you win the game/i),
  priorityUpgrades: estimate('upgrade', /end the run|additional cost|cannot|damage|advanc/i),
  utilityAssets: estimate('asset', /credit|draw|shuffle/i),
}

// Mulligan and installation priorities for the Runner.
export const engineCards = new Set([
  'magnum_opus', 'kati_jones', 'liberated_account', 'armitage_codebusting', 'professional_contacts',
  'desperado', 'prepaid_voicepad', 'temujin_contract', 'security_testing', 'beth_kilrain_chang',
  'bloo_moose', 'pad_tap', 'crowdfunding', 'symmetrical_visage', 'john_masanori', 'tri_maf_contact',
  'cezve', 'daily_casts', 'dr_nuka_vrolyck', 'dreamnet', 'environmental_testing', 'fermenter',
  'friend_of_a_friend', 'mystic_maemi', 'open_market', 'paladin_poemu', 'pennyshaver',
  'penumbral_toolkit', 'red_team', 'rezeki', 'telework_contract', 'the_class_act',
])
export const cashEvents = new Set([
  'lucky_find', 'day_job', 'easy_mark', 'dirty_laundry', 'account_siphon', 'peace_in_our_time',
  'bravado', 'carpe_diem', 'clean_getaway', 'creative_commission', 'raindrops_cut_stone',
  'strike_fund', 'sure_gamble', 'transfer_of_wealth',
])

// Bonuses for cards without a dedicated priority, including in the grip.
export const runnerTraits = {
  draw: estimate('runner', /\bdraw (?:\d+|X)/i),
  income: estimate('runner', /\b(?:gain|take|load) (?:\d+|X)\[credit\]|take all credits/i),
  multiaccess: estimate('runner', /additional cards?|additional access/i),
  disruption: estimate('runner', /sabotage|bypass|trash.*\bice\b/i),
}
