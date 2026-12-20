import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import { assetTriggers, cardHints, registry, turnActions } from '../registry.ts'
export { runnerTraits } from './runner/traits.ts'

// Automatic income for turn forecasts. Hosted payouts and conditional
// predictions are separate in cardHints.
export const turnPayout: Record<string, number> = {
  anthill_excavation_contract: 4, nico_campaign: 3,
  public_health_portal: 2, refuge_campaign: 2, otto_campaign: 2,
  bladderwort: 1, pad_campaign: 1, mental_health_clinic: 1, public_access_plaza: 1,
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
  // These conditional hits are inside card-specific continuations.
  damage: new Set([
    'argus_crackdown', 'door_to_door', 'kill_switch', 'punitive_counterstrike',
    'esca', 'front_company', 'hostile_architecture', 'nightmare_archive', 'prana_condenser',
    'chief_slee', 'contract_killer', 'dedicated_response_team', 'edge_of_world', 'fumiko_yamamori',
    'kuwinda_k4h1u3', 'mr_stone', 'project_junebug', 'psychic_field', 'shi_kyu', 'urban_renewal',
  ]),
  income: new Set([...Object.keys(turnPayout), 'ubiquitous_vig', 'idiosyncresis', 'mindscaping', 'wall_to_wall']),
  priorityAssets: new Set(['superdeep_borehole', 'wall_to_wall']),
  priorityUpgrades: new Set<string>(),
  protectsAccess: new Set<string>(),
  traces: new Set<string>(),
  utilityAssets: new Set<string>(),
}

// Deck style and trash priorities use public capabilities. Specific
// tactics evaluate the actual board, costs and currently legal actions.
for (const { id, side, type, subtypes } of Object.values(cards)) {
  if (side !== 'corp') continue
  const base = baseDesign(id)
  if (id !== base) {
    for (const trait of Object.values(corpTraits)) if (trait.has(base)) trait.add(id)
    if (turnPayout[base]) turnPayout[id] = turnPayout[base]
  }
  const rule = registry[id]
  if (rule.traces) corpTraits.traces.add(id)
  const h = cardHints[id]
  if (h?.front && cards[h.front]?.type === 'asset') corpTraits.priorityAssets.add(h.front)
  if (h?.directDamage || h?.tagDamage || h?.successDamage || h?.accessDamage || h?.firstAgendaDamage ||
      h?.netOnCorpTrash || h?.installedTrashNet || h?.successNet || h?.lastClickCore ||
      h?.serverTax?.net || rule.damageThreat || rule.threatensTurnStartDamage)
    corpTraits.damage.add(id)
  if (h?.refill?.credits || h?.economyAction?.credits || h?.incomeFromGrip || h?.deferredIncome || h?.cashOutPerAdvance ||
      h?.predictRDType || h?.startPayout || h?.startIncome || h?.protectedRemotePayoff === 'economy' ||
      h?.firstRunnerActionIncome || h?.newRemoteIncome || h?.recurringForIceRez || h?.bioroidDiscountPerClick ||
      rule.fundsRez || subtypes.includes('transaction') ||
      [rule.play, rule.rez, ...Object.values(rule.on ?? {})].some(effect =>
        (typeof effect?.order === 'object' && effect.order.income > 0) ||
        (effect?.subEffect?.credit && !effect.subEffect.creditLoss)))
    corpTraits.income.add(id)
  const mod = rule.mod
  if (type === 'asset') {
    if (corpTraits.damage.has(id) || h?.pointsOnAccessTrash || rule.advanceable || rule.changesTurnStartAdvancements ||
        rule.responseInstall || h?.recycleAdvance || h?.scoreOnAgendaAccess || h?.installedTrashCost ||
        h?.repeatEventCost || h?.firstRunnerActionIncome ||
        h?.searchToHand || h?.giveTags || h?.runnerDrawCap || h?.repeatClick || rule.blanksOpponent ||
        mod?.clicks || mod?.opposingClicks || mod?.preventBreak || mod?.lockHeap ||
        turnActions[id]?.some(action => action.side === 'corp'))
      corpTraits.priorityAssets.add(id)
    if (corpTraits.income.has(id) || rule.abilities || rule.rez || rule.on?.turnEnd ||
        rule.on?.score || rule.on?.cardDrawn || rule.on?.trash || rule.rezBeforeExpose ||
        mod?.handSize || mod?.noRunnerCurrent || mod?.extraCorpDraw)
      corpTraits.utilityAssets.add(id)
  }
  if (type === 'upgrade' && (h?.restrictAccessTrace !== undefined || h?.rescueOnSuccess ||
      h?.psi === 'endRun' || mod?.stealClicks || mod?.stealCost || mod?.stealGrip || mod?.stealNet || mod?.noSteal))
    corpTraits.protectsAccess.add(id)
  if (type === 'upgrade' && (h?.serverTax || h?.rescueOnSuccess || h?.destroyRoomTrace ||
      h?.rootRezDiscount || h?.supportsServer || h?.lastClickCore || h?.successNet || h?.noLocalBypass ||
      h?.locksRemoteUntilHQ || h?.spendTagToTrashProgram ||
      h?.rootTrace || h?.rootStrength || h?.rootTrash || rule.advanceable || rule.approachCost || rule.approachToll ||
      rule.on?.approach || rule.access || h?.psi || h?.trashToStop || h?.approachToll || h?.localScoreDiscount ||
      mod?.advancement || mod?.virtualAdvancements || mod?.stealClicks || mod?.stealCost || mod?.stealGrip ||
      h?.coreInsteadOfNet || mod?.handSize || mod?.jackProgram || mod?.stealNet ||
      mod?.noSteal || mod?.noSuccess || corpTraits.fastAdvance.has(id)))
    corpTraits.priorityUpgrades.add(id)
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

for (const { id, type, side, cost, subtypes } of Object.values(cards)) {
  if (side !== 'runner') continue
  const base = baseDesign(id), h = cardHints[id]
  if (type === 'event') {
    const clicks = 1 + Math.max(h?.extraPlayClicks ?? 0, subtypes.includes('double') ? 1 : 0)
    const net = (h?.refill?.credits ?? 0) - (cost ?? 0)
    if (cashEvents.has(base) || !h?.conditionalPlay && net > clicks + Number(!!h?.refill?.loseClick))
      cashEvents.add(id)
  } else if (engineCards.has(base) || h?.counterPayout && !h.counterPayout.handPenalty) engineCards.add(id)
}
