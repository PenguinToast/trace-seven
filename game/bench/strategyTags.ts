import { cards, type Deck } from '../catalog.ts'

// Overlapping packages for sampling and reporting. Count targets,
// enablers and payoffs from the printed list. A match does not establish
// the author's intent or that a pilot actually executed the combination.
export function strategyTags(d: Deck): string[] {
  const count = (...ids: string[]) => ids.reduce((n, id) => n + (d.cards[id] ?? 0), 0)
  const tags: string[] = []
  const tag = (name: string, condition: number | boolean) => { if (condition) tags.push(name) }
  const tally = new Map<string, number>()
  const n = (type: string) => tally.get(type) ?? 0
  let bigIce = 0, bigAgendas = 0, shortAgendas = 0
  for (const [id, copies] of Object.entries(d.cards)) {
    if (id === d.identity) continue
    const c = cards[id]
    if (!c) throw Error('Unknown strategy card ' + id)
    tally.set(c.type, n(c.type) + copies)
    for (const sub of c.subtypes) tally.set(sub, n(sub) + copies)
    if (c.type === 'ice' && (c.cost ?? 0) >= 6) bigIce += copies
    if (c.type === 'agenda' && (c.points ?? 0) >= 3) bigAgendas += copies
    if (c.type === 'agenda' && c.advancement === 3 && (c.points ?? 0) >= 2) shortAgendas += copies
  }

  if (d.side === 'corp') {
    const upgrades = count('ash_2x3zb9cy', 'caprice_nisei', 'manegarm_skunkworks', 'anoetic_void',
      'marcus_batty', 'border_control', 'red_herrings', 'ben_musashi')
    tag('no-ice', n('ice') === 0)
    tag('asset-spam', n('asset') >= 14)
    tag('mumbad-alliance', count('mumbad_city_hall') && n('alliance') >= 6)
    tag('museum-recursion', count('museum_of_history') && n('asset') >= 10)
    tag('breaker-bay-campaigns', count('breaker_bay_grid') && count('eve_campaign', 'adonis_campaign', 'marilyn_campaign') >= 3)
    tag('glacier', n('ice') >= 15 && (upgrades >= 3 && bigIce >= 3 || bigIce >= 7))
    tag('nisei-remote', count('nisei_mk_ii') && count('caprice_nisei', 'marcus_batty', 'anoetic_void'))
    tag('off-the-grid-lock', count('off_the_grid') && count('crisium_grid'))
    tag('big-ice-oversight', count('oversight_ai') >= 2 && bigIce >= 3)
    tag('grail-ice', n('grail') >= 6)
    tag('next-ice', n('next') >= 6)
    tag('bioroid-efficiency', n('bioroid') >= 6 && count('bioroid_efficiency_research', 'howler', 'brain_taping_warehouse'))
    tag('advanceable-ice', count('ice_wall', 'shadow', 'fire_wall', 'asteroid_belt', 'nebula', 'wormhole', 'orion', 'colossus') >= 3 &&
      count('mass_commercialization', 'trick_of_light', 'dedication_ceremony', 'firmware_updates', 'shipment_from_kaguya') >= 2)
    tag('fast-advance', shortAgendas >= 3 && count('biotic_labor', 'sansan_city_grid', 'trick_of_light', 'audacity', 'moon_pool') >= 2)
    tag('astro-train', count('astroscript_pilot_program') >= 2 && count('project_beale', 'fast_track', 'sansan_city_grid'))
    tag('committee-shipment', count('efficiency_committee') && count('shipment_from_sansan'))
    tag('shutdown-diagnostics', count('power_shutdown') && count('accelerated_diagnostics'))
    tag('moon-pool-archives', count('moon_pool') >= 2 && count('spin_doctor', 'hansei_review') >= 2)
    tag('forfeit', count('hostile_takeover', 'public_support', 'bifrost_array', 'false_lead') >= 2 &&
      count('archer', 'oberth_protocol', 'corporate_town', 'success') >= 2)
    tag('public-agenda', n('public') >= 5)
    tag('tag-advancement', count('psychographics', 'shipment_from_vladisibirsk') &&
      count('midseason_replacements', 'breaking_news', 'hard_hitting_news', 'oppo_research', 'nihilo_agent', 'data_raven') >= 2)
    tag('agenda-exchange', count('exchange_of_information') && bigAgendas >= 2)
    tag('tag-and-bag', count('scorched_earth', 'boom', 'traffic_accident', 'high_profile_target') >= 2 &&
      count('sea_source', 'hard_hitting_news', 'midseason_replacements', 'breaking_news', 'public_trail', 'oppo_research', 'data_raven') >= 2)
    tag('punitive', count('punitive_counterstrike') >= 2 && bigAgendas >= 2)
    tag('measured-response', count('measured_response') >= 2)
    tag('core-damage', count('cerebral_overwriter', 'cerebral_cast', 'self_destruct_chips',
      'sentinel_defense_program', 'brainstorm', 'viktor_1_0', 'janus_1_0', 'ontological_dependence') >= 5 &&
      count('cerebral_overwriter', 'brainstorm', 'sentinel_defense_program', 'ontological_dependence') >= 2)
    tag('mushin-traps', count('mushin_no_shin') && count('ronin', 'project_junebug', 'cerebral_overwriter', 'reversed_accounts') >= 2)
    tag('net-damage-ambush', count('snare', 'fetal_ai', 'psychic_field', 'project_junebug', 'shock') >= 5 &&
      count('neural_emp', 'house_of_knives', 'ronin', 'neural_katana') >= 3)
    tag('net-damage-grinder', count('bio_ethics_association', 'hostile_infrastructure', 'kakugo', 'bladderwort', 'house_of_knives') >= 4 &&
      count('fetal_ai', 'obokata_protocol', 'fujii_asset_retrieval', 'shock', 'snare', 'neural_emp', 'house_of_knives') >= 4)
    tag('genetics-prison', count('genetics_pavilion') && count('bio_ethics_association', 'hostile_infrastructure') >= 3)
    tag('archives-traps', count('shock', 'shi_kyu', 'breached_dome', 'news_team') >= 4)
    tag('program-lockout', count('ark_lockdown', 'chronos_project') &&
      count('hunter_seeker', 'power_shutdown', 'grim', 'archer', 'ichi_1_0', 'rototurret') >= 3)
    tag('current-denial', count('scarcity_of_resources', 'service_outage', 'targeted_marketing', 'manhunt', 'cerebral_static') >= 3)
  } else {
    const recur = count('clone_chip', 'simulchip', 'deja_vu', 'test_run', 'scavenge')
    tag('pawnshop-cache', count('aesops_pawnshop') && count('cache') >= 2)
    tag('wyldside-chronotype', count('wyldside') && count('adjusted_chronotype'))
    tag('faust-draw', count('faust') && count('wyldside', 'inject', 'earthrise_hotel', 'ive_had_worse', 'diesel') >= 4)
    tag('virus-recursion', n('virus') >= 6 && recur >= 3)
    tag('hivemind', count('hivemind') && count('progenitor', 'virus_breeding_ground', 'surge') >= 2)
    tag('fixed-strength', count('atman', 'yog_0', 'mimic', 'morning_star') >= 2 &&
      count('datasucker', 'leech', 'ice_carver', 'wyrm') >= 2)
    tag('cutlery', count('forked', 'knifed', 'spooned') >= 4)
    tag('caissa', n('caissa') >= 4)
    tag('rez-denial', count('xanadu', 'rook', 'tread_lightly') >= 2 &&
      count('vamp', 'lamprey', 'account_siphon', 'emergency_shutdown', 'crescentus', 'forged_activation_orders') >= 3)
    tag('siphon-recursion', count('account_siphon') >= 2 && count('same_old_thing', 'deja_vu') >= 2)
    tag('security-testing', count('security_testing') && count('desperado', 'john_masanori', 'datasucker') >= 2)
    tag('dlr-mill', count('data_leak_reversal') && count('paparazzi', 'joshua_b', 'wireless_net_pavilion', 'account_siphon') >= 2)
    tag('tag-management', count('solidarity_badge', 'citadel_sanctuary', 'new_angeles_city_hall') &&
      count('privileged_access', 'transfer_of_wealth', 'account_siphon', 'joshua_b') >= 3)
    tag('blackmail-recursion', count('blackmail') && count('same_old_thing', 'deja_vu') >= 2)
    tag('eater-keyhole', count('eater') && count('keyhole'))
    tag('apocalypse', count('apocalypse') >= 2)
    tag('deep-dive', count('deep_dive') >= 2)
    tag('medium-dig', count('medium') >= 2 && count('parasite', 'demolition_run', 'surge', 'grimoire') >= 2)
    tag('rd-lock', count('r_d_interface', 'conduit') >= 2 && count('the_makers_eye', 'indexing', 'equivocation', 'wake_implant_v2a_jrj', 'finality') >= 2)
    tag('sneakdoor-hq', count('sneakdoor_beta') && count('hq_interface', 'nerve_agent', 'emergency_shutdown', 'pheromones') >= 2)
    tag('hq-multiaccess', count('legwork', 'hq_interface', 'nerve_agent', 'docklands_pass') >= 3)
    tag('twinning', count('the_twinning') && count('cezve', 'ghost_runner', 'cloak', 'fencer_fueno', 'paladin_poemu', 'net_mercur') >= 2)
    tag('sabotage', count('chastushka', 'avgustina_ivanovskaya', 'time_bomb', 'marrow', 'nga', 'cacophony') >= 3)
    tag('prepaid-events', count('prepaid_voicepad') >= 2 && n('event') >= 14)
    tag('shaper-toolbox', count('self_modifying_code') >= 2 && recur >= 2)
    tag('test-run-scavenge', count('test_run') && count('scavenge'))
    tag('heap-breakers', count('paperclip', 'black_orchestra', 'mkultra') >= 3 && count('inject', 'frantic_coding', 'the_price') >= 2)
    tag('trojans', n('trojan') >= 6)
    tag('stealth', n('stealth') >= 3 && count('dagger', 'refractor', 'switchblade', 'blackstone', 'houdini', 'dai_v', 'penrose', 'afterimage', 'corsair'))
    tag('cloud-breakers', count('spike', 'shiv', 'crowbar') >= 5)
    tag('tech-trader', count('tech_trader') && count('clone_chip', 'spy_camera', 'spike', 'shiv', 'crowbar', 'fall_guy') >= 6)
    tag('nexus-link', count('security_nexus') && count('rabbit_hole', 'power_tap', 'underworld_contact') >= 3)
    tag('overmind-memory', count('overmind') >= 2 && count('brain_chip', 'the_toolbox', 'akamatsu_mem_chip', 'dyson_mem_chip') >= 2)
    tag('connection-apartment', count('off_campus_apartment') && n('connection') >= 6)
    tag('hyperdriver-combo', count('hyperdriver') >= 2 && count('notoriety', 'data_leak_reversal', 'keyhole', 'apocalypse', 'theophilius_bagbiter', 'ddos'))
    tag('endurance', count('endurance') >= 2)
  }
  return tags
}
