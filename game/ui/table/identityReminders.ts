import type { Face } from '../../types.ts'

type Reminder = { short: string; wide: string; owner?: string; passiveRow?: string }
const cue = (short: string, wide = short, owner?: string): Reminder => ({ short, wide, owner })

// These are memory aids, not rules or availability checks. Use the printed
// face for exact conditions, costs and timing. Index 0 is the shared front,
// so a secret Méliès campus never appears until its face is public.
// When an action button already explains the effect, the owner line
// covers the other ability, timing or restriction instead.
const reminders: Record<string, Reminder[]> = {
  a_teia_ip_recovery: [
    cue('2 remotes · Pair free', '2 remotes · Pair install free'),
  ],
  ampere_cybernetics_for_anyone: [
    cue('1 copy · Mix agendas', '1 copy · 2 agendas/faction'),
  ],
  arissana_rocha_nahu_street_artist: [
    cue('Mid-run install', 'Run install · Trojans stay', 'Run · Trojans stay'),
  ],
  au_co_the_gold_standard_in_clones: [
    cue('Power · Filter R&D', 'Damage/HQ trash · Filter R&D'),
  ],
  az_mccaffrey_mechanical_prodigy: [
    cue('Install discount −1₡', 'Job, connection, gear · First −1₡'),
  ],
  bangun_when_disaster_strikes: [
    cue('Faceup · Meat + tag', 'Faceup agenda · 2 meat, tag'),
  ],
  barry_baz_wong_tri_maf_veteran: [
    cue('Ice rez → Install', 'Ice rez → Resource or gear'),
  ],
  captain_padma_isbister_intrepid_explorer: [
    cue('R&D run · Charge 1', 'First R&D run → Charge 1'),
  ],
  dewi_subrotoputri_pedagogical_dhalang: [
    cue('Full MU · Flip for 1₡', 'Hit, full MU · Flip for 1₡'),
    cue('Free MU · Flip, draw', 'Hit, free MU · Flip and draw'),
  ],
  earth_station_sea_headquarters: [
    cue('1 remote · HQ +1₡', '1 remote · HQ +1₡ · Can flip', '1 remote · HQ +1₡'),
    {
      ...cue('Remote +6₡ · HQ flip', '1 remote +6₡ · HQ hit flips', '1 remote · Run +6₡'),
      passiveRow: 'HQ success flips back',
    },
  ],
  editorial_division_ad_nihilum: [
    cue('Bad pub → Search', 'First bad pub · Search R&D'),
  ],
  epiphany_analytica_nations_undivided: [
    cue('Power · R&D install', 'Steal/trash · Power, install', 'Steal/trash · Power'),
  ],
  esa_afontov_eco_insurrectionist: [
    cue('Core draw, sabotage', 'Core → Draw 1, sabotage 2'),
  ],
  gamenet_where_dreams_are_real: [
    cue('Run taxes → +1₡', 'Run · Corp drains credits → +1₡'),
  ],
  haas_bioroid_precision_design: [
    cue('HQ +1 · Score, return', 'HQ +1 · Score → Recover 1'),
  ],
  hiram_0mission_svensson_shadow_of_the_past: [
    cue('Hardware · See R&D', 'Install/trash gear · See R&D'),
  ],
  hoshiko_shiro_untold_protagonist: [
    cue('Access · Flip, +2₡', 'End · Access → Flip, +2₡'),
    cue('Draw, −1₡ · Flip back', 'Draw, −1₡ · No access flips'),
  ],
  hyoubu_institute_absolute_clarity: [
    cue('Reveal · First +1₡', 'Reveal grip/stack · First +1₡', 'First reveal → +1₡'),
  ],
  issuaq_adaptics_sustaining_diversity: [
    cue('Late score · Goal −1', 'Delayed score → Goal −1'),
  ],
  jinteki_restoring_humanity: [
    cue('Hidden Archives +1₡', 'End · Hidden Archives +1₡'),
  ],
  lat_ethical_freelancer: [
    cue('Grip = HQ → Draw', 'End · Grip = HQ → Draw 1'),
  ],
  leo_construction_labor_solutions: [
    cue('Bioroid → End run', 'Trash local bioroid → End run', 'Rezzed at run server'),
  ],
  magdalene_keino_chemutai_cryptarchitect: [
    cue('Discard · Install 1', 'Discard down → Install 1'),
  ],
  melies_u_only_the_brightest: [
    cue('Secret central · +1₡', 'Central hit flips · Else +1₡'),
    cue('HQ flip → Recover', 'HQ flip · Trash to recover'),
    cue('R&D flip → Recover', 'R&D flip · Trash to recover'),
    cue('Archives flip · Return', 'Archives · Trash to recover'),
  ],
  mercury_chrome_libertador: [
    cue('No breaks · +1 card', 'HQ/R&D · No breaks +1 card'),
  ],
  mirrormorph_endless_iteration: [
    cue('3 distinct · 1₡ or act', '3 distinct · 1₡ or action'),
  ],
  muslihat_multifarious_marketeer: [
    cue('Start · Check stack', 'Take top breaker/run event'),
  ],
  nbn_reality_plus: [
    cue('Tag · 2₡ or draw 2', 'First tag → 2₡ or draw 2'),
  ],
  nebula_talent_management_making_stars: [
    cue('Op · Flip and +1₡', 'Play op · End +1₡ and flip'),
    cue('Op +click · HQ/R&D', 'Op +1 click · HQ/R&D flips'),
  ],
  nova_initiumia_catalyst_impetus: [
    cue('One copy per card', 'One copy of each card'),
  ],
  nuvem_sa_law_of_the_land: [
    cue('Filter R&D · +2₡', 'Op/expendable · R&D trash +2₡'),
  ],
  nyusha_sable_sintashta_symphonic_prodigy: [
    cue('Mark hit → +1 click', 'Mark · First hit gives 1 click'),
  ],
  ob_superheavy_logistics_extract_export_excel: [
    cue('Trash → Replace', 'Trash rezzed → Rez cost −1'),
  ],
  poetri_luxury_brands_all_the_rage: [
    cue('Score/steal · Install', 'Install · Score R&D, steal HQ'),
  ],
  pravdivost_consulting_political_solutions: [
    cue('Success → Advance', 'First success → Advance 1'),
  ],
  pt_untaian_lifes_building_blocks: [
    cue('HQ ≤3 · Late advance', 'End · HQ ≤3 · 1₡ to advance'),
  ],
  rene_loup_arcemont_party_animal: [
    cue('Trash · 1₡ and draw', 'Access trash · 1₡ and draw'),
  ],
  ryo_phoenix_ono_out_of_the_ashes: [
    cue('Sub then hit · HQ, 1₡', 'Hit after sub · 1₡, HQ trash'),
  ],
  sebastiao_souza_pessoa_activist_organizer: [
    cue('Tags · Install, HQ tax', 'Tag install · Trash costs HQ'),
  ],
  synapse_global_faster_than_thought: [
    cue('Tag off · Install / 2₡', 'Tag off · Install · Clear +2₡', 'First tag off · Install'),
  ],
  tao_salonga_telepresence_magician: [
    cue('Agenda → Swap ice', 'Score/steal → Swap 2 ice'),
  ],
  the_catalyst_convention_breaker: [cue('No special ability')],
  the_syndicate_profit_over_principle: [cue('No special ability')],
  the_zwicky_group_invisible_hands: [
    cue('Agenda/op ₡ · Draw', 'Agenda/op gain ₡ → Draw'),
  ],
  thule_subsea_safety_below: [
    cue('Steal → Core or pay', 'Steal · 1 core or 1 click + 2₡'),
  ],
  thunderbolt_armaments_peace_through_power: [
    cue('AP/destroyer +1, sub', 'AP/destroyer · Rez +1, sub'),
  ],
  topan_ormas_leader: [
    cue('Install −2₡ · 1 meat', 'Install −2₡ · Take 1 meat', 'Once a turn · −2₡'),
  ],
  virtual_intelligence_p_i_you_can_call_me_vic: [
    cue('Draw 1 · Clear 1 tag', 'Once a turn · Draw, −1 tag', 'Once per turn'),
  ],
  weyland_consortium_built_to_last: [
    cue('Advance at 0 · +2₡', 'Advance from 0 → Gain 2₡'),
  ],
  zahya_sadeghi_versatile_smuggler: [
    cue('HQ/R&D access +1₡', 'HQ/R&D · +1₡ per access'),
  ],
}

export function identityReminder({ id, face = 0 }: Pick<Face, 'id' | 'face'>): Reminder | undefined {
  return id ? reminders[id]?.[face] : undefined
}
