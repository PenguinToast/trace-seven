import { baseDesign } from '../reboot.ts'
import { cards } from '../catalog.ts'
import { advanceable, assetTriggers, cardHints, turnActions } from '../registry.ts'
export { runnerTraits } from './runner/traits.ts'

// Automatic income for turn forecasts. Hosted payouts and conditional
// predictions are separate in cardHints.
export const turnPayout: Record<string, number> = {
  anthill_excavation_contract: 4, nico_campaign: 3,
  public_health_portal: 2, refuge_campaign: 2, otto_campaign: 2,
  bladderwort: 1, pad_campaign: 1, mental_health_clinic: 1, public_access_plaza: 1,
}

// These are hint preferences for prints whose tactics aren't captured
// by the public estimates below. Never evaluate an ability to rank it.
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
    'bio_ethics_association', 'bladderwort', 'clearinghouse', 'complete_image', 'neurospike',
    'reaper_function',
    'argus_crackdown', 'door_to_door', 'kill_switch', 'punitive_counterstrike',
    'esca', 'front_company', 'hostile_architecture', 'nightmare_archive', 'prana_condenser',
    'chief_slee', 'contract_killer', 'dedicated_response_team', 'edge_of_world', 'fumiko_yamamori',
    'kuwinda_k4h1u3', 'mr_stone', 'project_junebug', 'psychic_field', 'shi_kyu', 'urban_renewal',
  ]),
  income: new Set([
    ...Object.keys(turnPayout), 'ubiquitous_vig', 'idiosyncresis', 'mindscaping', 'wall_to_wall',
    'advanced_assembly_lines', 'charlotte_cacador', 'daily_quest', 'haas_bioroid_engineering_the_future',
    'indian_union_stock_exchange', 'jinteki_restoring_humanity', 'nasx', 'rolling_brownout',
    'server_diagnostics', 'the_outfit_family_owned_and_operated', 'tiered_subscription',
    'transparency_initiative', 'weyland_consortium_building_a_better_world',
    'weyland_consortium_built_to_last',
  ]),
  priorityAssets: new Set([
    'superdeep_borehole', 'wall_to_wall',
    'blacklist', 'cohort_guidance_program', 'hearts_and_minds', 'trieste_model_bioroids',
  ]),
  priorityUpgrades: new Set([
    'angelique_garza_correa', 'anoetic_void', 'ben_musashi', 'cayambe_grid', 'crisium_grid',
    'cyberdex_virus_suite', 'daniela_jorge_inacio', 'disposable_hq', 'flagship', 'forced_connection', 'ganked',
    'increased_drop_rates', 'intake', 'mavirus', 'mr_hendrik', 'old_hollywood_grid', 'port_anson_grid',
    'prisec', 'product_placement', 'red_herrings', 'research_station', 'satellite_grid', 'strongbox', 'tempus',
  ]),
  protectsAccess: new Set([
    'ben_musashi', 'daniela_jorge_inacio', 'old_hollywood_grid', 'red_herrings', 'strongbox',
  ]),
  traces: new Set([
    'amani_senai', 'archangel', 'ash_2x3zb9cy', 'assassin', 'bernice_mai', 'broadcast_square', 'burke_bugs',
    'caduceus', 'checkpoint', 'data_hound', 'data_raven', 'door_to_door', 'draco', 'drone_screen', 'eavesdrop',
    'enforcing_loyalty', 'executive_functioning', 'flare', 'forced_connection', 'foxfire', 'gemini',
    'gutenberg', 'hard_hitting_news', 'hatchet_job', 'hellion_alpha_test', 'hellion_beta_test', 'holmegaard',
    'hunter', 'ichi_1_0', 'ichi_2_0', 'information_overload', 'intake', 'invasion_of_privacy', 'ip_block',
    'kill_switch', 'kuwinda_k4h1u3', 'macrophage', 'manhunt', 'matrix_analyzer', 'midseason_replacements',
    'muckraker', 'nbn_controlling_the_message', 'news_hound', 'paper_trail', 'power_grid_overload',
    'punitive_counterstrike', 'reboot_doublespeak', 'reboot_foxtrot', 'resistor', 'restructured_datapool',
    'sagittarius', 'salvage', 'scapenet', 'sea_source', 'searchlight', 'self_destruct', 'shadow',
    'sherlock_1_0', 'sherlock_2_0', 'shinobi', 'siu', 'snatch_and_grab', 'snoop', 'surveyor', 'sync_bre',
    'taurus', 'tempus', 'thoth', 'threat_level_alpha', 'tmi', 'traffic_analyzer', 'trebuchet', 'trojan_horse',
    'troll', 'turnpike', 'uroboros', 'veritas', 'vikram_1_0', 'viktor_2_0', 'viper', 'virgo', 'waiver',
    'warroid_tracker', 'winchester',
  ]),
  utilityAssets: new Set([
    'alexa_belsky', 'alix_t4lb07', 'allele_repression', 'amani_senai', 'b_1001', 'bass_ch1r180g4',
    'bioroid_work_crew', 'c_i_fund', 'calvin_b4l3y', 'chief_slee', 'contract_killer', 'cybernetics_court',
    'cybersand_harvester', 'daily_business_show', 'docklands_crackdown', 'dr_vientiane_keeling',
    'drago_ivanov', 'drudge_work', 'echo_chamber', 'elizabeth_mills', 'elizas_toybox', 'estelle_moon',
    'executive_boot_camp', 'executive_search_firm', 'expose', 'false_flag', 'gene_splicer', 'grndl_refinery',
    'haas_arcology_ai', 'hostile_architecture', 'hostile_infrastructure', 'humanoid_resources',
    'isabel_mcguire', 'it_department', 'jackson_howard', 'janaina_jk_dumont_kindelan', 'kala_ghoda_real_tv',
    'lady_liberty', 'lakshmi_smartfabrics', 'levy_university', 'lily_lockwell', 'long_term_investment',
    'magistrate_revontulet', 'malia_z0l0k4', 'mark_yale', 'mca_austerity_policy', 'moon_pool',
    'mumbad_city_hall', 'mumbad_construction_co', 'nanoetching_matrix', 'ngo_front', 'nihilo_agent',
    'pad_factory', 'phat_gioan_baotixita', 'political_dealings', 'prana_condenser', 'public_support',
    'quarantine_system', 'raman_rai', 'reality_threedee', 'reboot_project_genesis', 'reconstruction_contract',
    'reversed_accounts', 'rex_campaign', 'ronald_five', 'ronin', 'roughneck_repair_squad', 'sealed_vault',
    'shannon_claire', 'spin_doctor', 'storgotic_resonator', 'superdeep_borehole', 'team_sponsorship',
    'tenma_line', 'test_ground', 'the_news_now_hour', 'the_powers_that_be', 'trieste_model_bioroids',
    'urban_renewal', 'vaporframe_fabricator', 'vera_ivanovna_shuyskaya', 'whampoa_reclamation',
    'working_prototype', 'worlds_plaza', 'zaibatsu_loyalty', 'zealous_judge',
  ]),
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
  const h = cardHints[id]
  if (h?.front && cards[h.front]?.type === 'asset') corpTraits.priorityAssets.add(h.front)
  if (h?.directDamage || h?.tagDamage || h?.successDamage || h?.accessDamage || h?.firstAgendaDamage ||
      h?.netOnCorpTrash || h?.installedTrashNet || h?.successNet || h?.lastClickCore ||
      h?.serverTax?.net)
    corpTraits.damage.add(id)
  if (h?.refill?.credits || h?.economyAction?.credits || h?.incomeFromGrip || h?.deferredIncome || h?.cashOutPerAdvance ||
      h?.predictRDType || h?.startPayout || h?.startIncome || h?.protectedRemotePayoff === 'economy' ||
      h?.firstRunnerActionIncome || h?.newRemoteIncome || h?.recurringForIceRez || h?.bioroidDiscountPerClick ||
      subtypes.includes('transaction'))
    corpTraits.income.add(id)
  if (type === 'asset') {
    if (corpTraits.damage.has(id) || h?.pointsOnAccessTrash || advanceable.has(id) || h?.recycleAdvance || h?.scoreOnAgendaAccess || h?.installedTrashCost ||
        h?.repeatEventCost || h?.firstRunnerActionIncome ||
        h?.searchToHand || h?.giveTags || h?.runnerDrawCap || h?.repeatClick || turnActions[id]?.some(action => action.side === 'corp'))
      corpTraits.priorityAssets.add(id)
    if (corpTraits.income.has(id)) corpTraits.utilityAssets.add(id)
  }
  if (type === 'upgrade' && (h?.restrictAccessTrace !== undefined || h?.rescueOnSuccess || h?.psi === 'endRun'))
    corpTraits.protectsAccess.add(id)
  if (type === 'upgrade' && (h?.serverTax || h?.rescueOnSuccess || h?.destroyRoomTrace ||
      h?.rootRezDiscount || h?.supportsServer || h?.lastClickCore || h?.successNet || h?.noLocalBypass ||
      h?.locksRemoteUntilHQ || h?.spendTagToTrashProgram ||
      h?.rootTrace || h?.rootStrength || h?.rootTrash || advanceable.has(id) ||
      h?.psi || h?.trashToStop || h?.approachToll || h?.localScoreDiscount ||
      h?.coreInsteadOfNet || corpTraits.fastAdvance.has(id)))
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
