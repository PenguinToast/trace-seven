import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import { disposableBypass } from '../specialBreakers.ts'

// Small installation and tutoring bonuses. Never execute a positional
// rule to guess a payoff from an unseen hand or assume an action is legal.
export const runnerTraits = {
  basicDrawReward: new Set([
    'symmetrical_visage',
  ]),
  historicalMemory: new Set([
    'akamatsu_mem_chip', 'astrolabe', 'blackguard', 'box_e', 'chaos_theory_wunderkind', 'comet', 'cyberdelia',
    'cybersolutions_mem_chip', 'daredevil', 'desperado', 'doppelganger', 'dyson_mem_chip', 'grimoire',
    'heartbeat', 'llds_memory_diamond', 'logos', 'maui', 'maw', 'maya', 'minds_eye', 'mirror', 'monolith',
    'obelus', 'paragon', 'patchwork', 'polyhistor', 'q_coherence_chip', 'reboot_blackguard', 'reboot_box_e',
    'reboot_chaos_theory_wunderkind', 'reboot_comet', 'reboot_cybersolutions_mem_chip', 'reboot_doppelganger',
    'reboot_dyson_mem_chip', 'reboot_logos', 'reboot_monolith', 'reboot_spinal_modem', 'reboot_the_toolbox',
    'reboot_vigil', 'reflection', 'security_nexus', 'sifr', 'spinal_modem', 'the_gauntlet', 'the_toolbox',
    'turntable', 'ubax', 'vigil', 'zamba',
  ]),
  historicalRecurring: new Set([
    'cloak', 'compromised_employee', 'crash_space', 'cyberfeeder', 'cybsoft_macrodrive',
    'dyson_fractal_generator', 'ele_smoke_scovak_cynosure_of_the_net', 'inside_man', 'lockpick', 'maui',
    'multithreader', 'net_celebrity', 'omni_drive', 'paricia', 'pheromones', 'prepaid_voicepad',
    'public_terminal', 'reboot_cloak', 'reboot_compromised_employee', 'reboot_crash_space',
    'reboot_cyberfeeder', 'reboot_cybsoft_macrodrive', 'reboot_dyson_fractal_generator', 'reboot_inside_man',
    'reboot_net_celebrity', 'reboot_omni_drive', 'reboot_pheromones', 'reboot_public_terminal',
    'reboot_sahasrara', 'reboot_silencer', 'reboot_spinal_modem', 'reboot_the_toolbox',
    'reboot_whizzard_master_gamer', 'sahasrara', 'scrubber', 'silencer', 'spinal_modem', 'the_toolbox',
    'whizzard_master_gamer',
  ]),
  draw: new Set([
    'aaron_marron', 'abaasy', 'amanuensis', 'aniccam', 'armand_geist_walker_tech_lord', 'astrolabe',
    'bahia_bands', 'beth_kilrain_chang', 'blockade_runner', 'blueberry_diesel', 'bug_out_bag', 'capstone',
    'chop_bot_3000', 'chrysopoeian_skimming', 'crowdfunding', 'daredevil', 'deuces_wild',
    'dewi_subrotoputri_pedagogical_dhalang', 'drug_dealer', 'duggars', 'earthrise_hotel', 'first_responders',
    'gourmand', 'hoshiko_shiro_untold_protagonist', 'in_the_groove', 'independent_thinking', 'jailbreak',
    'john_masanori', 'joy_ride', 'knickknack_obrian', 'labor_rights', 'lat_ethical_freelancer', 'lawyer_up',
    'lie_low', 'lilypad', 'liza_talking_thunder_prominent_legislator', 'mache', 'mars_for_martians',
    'masterwork_v37', 'maxx_maximum_punk_rock', 'moshing', 'mr_li', 'muertos_gang_member', 'net_mercur',
    'nurse_hanh', 'obelus', 'off_campus_apartment', 'office_supplies', 'oracle_may', 'patron', 'polyhistor',
    'raindrops_cut_stone', 'reaver', 'reboot_capstone', 'reboot_chop_bot_3000', 'reboot_crowdfunding',
    'reboot_earthrise_hotel', 'reboot_independent_thinking', 'reboot_lawyer_up', 'reboot_mr_li',
    'reboot_muertos_gang_member', 'reboot_oracle_may', 'reboot_patron', 'reboot_respirocytes', 'reboot_snikr',
    'reboot_sports_hopper', 'reboot_tallie_perrault', 'reboot_vigil', 'reboot_window', 'reboot_wyldside',
    'rene_loup_arcemont_party_animal', 'respirocytes', 'rng_key', 'safety_first', 'sell_out', 'side_hustle',
    'solidarity_badge', 'spec_work', 'sports_hopper', 'stoneship_chart_room', 'tallie_perrault',
    'the_class_act', 'ubax', 'umbrella', 'underdome_irregulars', 'vigil',
    'virtual_intelligence_p_i_you_can_call_me_vic', 'window', 'word_on_the_street', 'wyldside',
    'zenit_chip_jz_2mj', 'zer0',
  ]),
  income: new Set([
    'acacia', 'account_siphon', 'aeneas_informant', 'aesops_pawnshop', 'algo_trading', 'au_revoir',
    'bahia_bands', 'bank_job', 'beth_kilrain_chang', 'bloo_moose', 'bukhgalter', 'cache', 'calling_in_favors',
    'compromised_employee', 'consume', 'crowdfunding', 'cyberdelia', 'dadiana_chacon', 'data_dealer',
    'data_folding', 'demolisher', 'deuces_wild', 'dewi_subrotoputri_pedagogical_dhalang', 'diversion_of_funds',
    'dreamnet', 'embezzle', 'environmental_testing', 'exclusive_party', 'fall_guy', 'falsified_credentials',
    'freelance_coding_contract', 'friend_of_a_friend', 'gabriel_santiago_consummate_professional',
    'gorman_drip_v1', 'grifter', 'guinea_pig', 'hard_at_work', 'hoshiko_shiro_untold_protagonist',
    'hot_pursuit', 'iain_stirling_retired_spook', 'in_the_groove', 'info_bounty', 'inject', 'into_the_depths',
    'isolation', 'ixodidae', 'keiko', 'ken_express_tenma_disappeared_clone', 'keros_mcintyre',
    'knickknack_obrian', 'kyuban', 'los_data_hijacker', 'makler', 'mars_for_martians', 'meeting_of_minds',
    'mobius', 'moshing', 'nathaniel_gnat_hall_one_of_a_kind', 'net_mercur', 'no_free_lunch', 'office_supplies',
    'open_market', 'oracle_may', 'order_of_sol', 'pad_tap', 'pan_weave', 'pantograph', 'paragon',
    'peace_in_our_time', 'penumbral_toolkit', 'power_nap', 'power_tap', 'power_to_the_people', 'psych_mike',
    'queens_gambit', 'raindrops_cut_stone', 'reboot_account_siphon', 'reboot_aesops_pawnshop',
    'reboot_au_revoir', 'reboot_compromised_employee', 'reboot_crowdfunding', 'reboot_fall_guy',
    'reboot_gabriel_santiago_consummate_professional', 'reboot_grifter', 'reboot_hard_at_work',
    'reboot_iain_stirling_retired_spook', 'reboot_ixodidae', 'reboot_ken_express_tenma_disappeared_clone',
    'reboot_oracle_may', 'reboot_order_of_sol', 'reboot_pad_tap', 'reboot_power_tap',
    'reboot_power_to_the_people', 'reboot_synaptic_remodulator', 'reboot_three_steps_ahead',
    'reboot_zona_sul_shipping', 'red_team', 'rene_loup_arcemont_party_animal', 'rent_rioters', 'rezeki',
    'rng_key', 'rogue_trading', 'ryo_phoenix_ono_out_of_the_ashes', 'saci', 'scheherazade', 'security_testing',
    'sell_out', 'side_hustle', 'smartware_distributor', 'spec_work', 'stowaway', 'supercorridor',
    'symmetrical_visage', 'tapwrm', 'tech_trader', 'temujin_contract', 'the_artist', 'the_tungsten_tailor',
    'three_steps_ahead', 'transfer_of_wealth', 'underworld_contact', 'valentina_ferreira_carvalho',
    'wasteland', 'wildcat_strike', 'windfall', 'word_on_the_street', 'zahya_sadeghi_versatile_smuggler',
    'zamba', 'zer0', 'zona_sul_shipping',
  ]),
  runFirst: new Set([
    'always_be_running',
  ]),
  multiaccess: new Set([
    'climactic_showdown', 'severnius_stim_implant', 'black_hat', 'akiko_nisei_head_case',
    'mu_safecracker', 'the_gauntlet',
  ]),
  disruption: new Set([
    ...disposableBypass, 'climactic_showdown', 'chastushka', 'avgustina_ivanovskaya', 'marrow', 'time_bomb',
    'arruaceiras_crew', 'baklan_bochkin', 'corsair', 'datasucker', 'leech',
  ]),
}

for (const { id, side } of Object.values(cards)) {
  if (side !== 'runner') continue
  const hint = cardHints[id]
  if (hint?.damageDraw || hint?.iceRezDraw || hint?.heapInstallDraw || hint?.stealBonus?.draw || hint?.cycleHand ||
    hint?.drawBeforeRun || hint?.drawBoth || hint?.cycleGrip || hint?.drawBySacrifice || hint?.selectFromStack ||
    hint?.economyAction?.drawPerPower || hint?.refill?.draw || hint?.economyAction?.draw || hint?.clickDraw || hint?.firstSuccessDraw ||
    hint?.possibleDraw || hint?.firstCore?.draw || hint?.extraBasicDraw || hint?.drawOnGripTrash ||
    hint?.optionalDraw || hint?.optional?.kind === 'millToDraw' || hint?.drawRemainingClicks ||
    hint?.hostDrawLimit || hint?.resetStack?.draw || hint?.virus?.drawCost)
    runnerTraits.draw.add(id)
  if (hint?.counterPayout || hint?.delayedRunReward || hint?.trashCentralIncome || hint?.cycleHand || hint?.stealBonus ||
    hint?.setCredits || hint?.runIncome?.perAccess || hint?.breakerBankOnSuccess || hint?.chargeOnCentralSuccess ||
    hint?.createEvents && cardHints[hint.createEvents.id]?.refill?.credits ||
    hint?.refill?.credits || hint?.economyAction?.credits || hint?.economyAction?.takeAll ||
    hint?.powerIncome?.gain || hint?.startPayout || hint?.runIncome?.success || hint?.runIncome?.after ||
    hint?.runIncome?.perIce || hint?.virus?.cashPerCounter)
    runnerTraits.income.add(id)
  if (hint?.trashInstalledForAccess || hint?.access?.cards || hint?.alternateAccess?.bonus)
    runnerTraits.multiaccess.add(id)
  if (hint?.rezTax || hint?.cheapIceDemolition || hint?.trashFirstRD || hint?.bottomAccess || hint?.centralSabotage ||
    hint?.freeAccessTrash || hint?.drainCorp || hint?.drainOnAdvance || hint?.maxIceRezzes !== undefined ||
    hint?.bypassDuringRun || hint?.bypassIce || hint?.optional?.kind === 'bypass' ||
    hint?.firstCore?.sabotage || hint?.virus?.derezAt)
    runnerTraits.disruption.add(id)
}
