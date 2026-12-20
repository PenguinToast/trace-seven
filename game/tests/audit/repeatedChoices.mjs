// Every listener in a high-frequency window needs a deliberate answer to
// "Can the same player decline this repeatedly without learning anything?"
// New optional abilities should use the rule-level shortcuts. These cases
// cannot share a decline, or already settle automatically.
const individual = {
  memoryFull: { 'Mandatory flip. The new face has no listener': 'reboot_subsidized_processor' },
  access: {
    'Never matches a discarded card':
      'bangun_when_disaster_strikes casting_call watch_the_world_burn by_any_means salsette_slums',
    'Records a title or consumes the first matching occurrence':
      'charm_offensive credit_crash edward_kim_humanitys_hammer reboot_edward_kim_humanitys_hammer neutralize_all_threats power_to_the_people reboot_power_to_the_people rng_key',
    'Only the first HQ card offers an optional trash': 'reboot_for_the_laughs',
    'The marked access mandates a trash': 'reboot_the_horde_defiant_disenfrancistos',
    'Mandatory Corp effects on agendas': 'kill_switch franchise_city reboot_franchise_city',
  },
  encounter: {
    'Unique, console or identity. A different ice is a new offer':
      'alarm_clock baklan_bochkin devil_charm fransofia_ward stick_and_poke security_nexus sifr rielle_kit_peddler_transhuman nasir_meidan_cyber_explorer reboot_nasir_meidan_cyber_explorer nero_severn_information_broker null_whistleblower',
    'Only the source of this run can match':
      'always_have_a_backup_plan s_dobrado compile inside_job recon reboot_recon rigged_results dianas_hunt spear_phishing charlatan feint reboot_feint',
    'Automatic, or attached to a specific ice or server': 'chisel berserker scrubbed reboot_scrubbed eavesdrop zato_city_grid',
  },
  break: {
    'Mandatory cost, reward or damage':
      'gold_farmer the_tungsten_tailor bailiff reboot_bailiff chiyashi synth_dna_modification henry_phillips',
    'First break on the host only': 'flux_capacitor',
    'Declines are scoped to a paid break plan': 'e3_feedback_implants',
  },
  spendOutside: { 'Declines are scoped to a paid break plan': 'shackleton_grid' },
  spendInstalled: { 'First occurrence each turn': 'keiko the_twinning' },
  spendStealth: { 'First occurrence each run': 'net_mercur' },
  iceBreakClick: { 'Automatic extra click': 'tyr' },
  fire: { 'Automatic placement per subroutine': 'raindrops_cut_stone' },
  beforeBreak: {
    'Each interrupt protects different numbered rows on this ice': 'tyrs_hand reboot_tyrs_hand',
    'A mandatory cost for this break': 'armored_servers',
  },
  beforeEncounter: { 'Prevention depends on the incoming ice ability': 'airbladex_jsrf_ed hunting_grounds' },
  encounterEnd: {
    'Mandatory, or tied to the ice or breaker actually used':
      'cloud_eater gamedragon_pro knowledge_seeker miraju anansi chum reboot_chum brahman tycoon crypsis faerie weyland_consortium_builder_of_nations chief_slee mason_bellamy',
  },
  beforeArchivesAccess: {},
  archivesFlipped: { 'One mandatory draw for the group': 'nurse_hanh' },
  accessEnd: { 'No discarded accesses. The next hidden card is new information': 'maya maw aeneas_informant reboot_refragmenter' },
  accessTrash: {
    'First occurrence each turn': 'rene_loup_arcemont_party_animal mache',
    'Automatic counter': 'audrey_v2',
  },
  accessCount: {
    'Once per breach. Each source can change the threshold or quota for the next':
      'pretty_mary_da_silva medium rip_deal deep_data_mining nerve_agent reboot_nerve_agent',
  },
  trash: {
    'First central access trash each turn. The Corp chooses a card from HQ': 'reboot_human_rights_riot',
    'Automatic income per Corp card trashed during a central run': 'reboot_glee',
    'Limited per turn or already handles the whole group':
      'storgotic_resonator demolisher aniccam buffer_drive hostile_architecture ob_superheavy_logistics_extract_export_excel solidarity_badge epiphany_analytica_nations_undivided nuvem_sa_law_of_the_land aggressive_trendsetting au_co_the_gold_standard_in_clones cacophony nbn_controlling_the_message warroid_tracker wasteland reaver ar_enhanced_security',
    'Mandatory, reveals information or checks hosting':
      'saisentan yakov_erikovich_avdakov hiram_0mission_svensson_shadow_of_the_past hostile_infrastructure ronald_five reboot_ronald_five gravedigger armand_geist_walker_tech_lord tech_trader netchip q_coherence_chip',
  },
}

// These windows delimit separate game events. Copies can still share an
// answer when a design opts in, but a new event needs a new decision.
// Deliberately do not default new event names to this policy.
const separate = new Set([
  'setup openingStack turnStart afterMandatoryDraw turnEnd fundDeposit fundInterest',
  'action actionEnd install advance play played usedHardware moveGrid rez derez unblanked weakHost',
  'beforeScore score steal forfeit runnerAddedAgenda purge powerAdded',
  'runStart beforeApproach approachIce fullBreak passIce bypass passAllIce approachServer wouldEndRun jackOut jackedOut',
  'success unsuccessful replaceBreach breach cleanBreach afterAttackedBreach runEnd firstRunClickLost',
  'beforeTag tag avoidedTag removeTag beforeDamage damage beforeBadPub badPub beforeTrace successfulTrace secretBid',
  'beforeDraw draw cardDrawn discard beforeExpose expose searchedStack noGrip',
  'agendaOpCredit basicCredit cardIncome firstCorpIncome noCredits',
].flatMap(names => names.split(' ')))

export function checkRepeatedChoices(registry) {
  for (const [id, d] of Object.entries(registry)) {
    for (const timing of Object.keys(d.on ?? {}))
      if (!Object.hasOwn(individual, timing) && !separate.has(timing))
        throw Error('Review repeated decisions for the new ' + timing + ' timing window on ' + id)
  }
  for (const [timing, reasons] of Object.entries(individual)) {
    const cases = new Set(Object.values(reasons).flatMap(ids => ids.split(' ')))
    for (const [id, d] of Object.entries(registry)) {
      const listens = !!d.on?.[timing] || (timing === 'access' && d.nonTrashAccess)
      if (!listens) continue
      if (timing === 'trash' && d.on.trash.repeatCounters) continue
      if (d.declineRest?.timing === timing) {
        if (timing === 'access' && d.nonTrashAccess && d.on?.access)
          throw Error(id + ' needs separate decline scopes for its two access abilities')
        continue
      }
      if (!cases.delete(id))
        throw Error(
          'Review repeated ' +
            timing +
            ' prompts on ' +
            id +
            '. Use declineRest for a pure optional effect, or document why each occurrence must resolve separately.',
        )
    }
    if (cases.size) throw Error('Outdated ' + timing + ' exceptions: ' + [...cases].join(', '))
  }
}
