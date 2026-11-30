// Bring both support cards for the chosen focus. The other signatures
// need to work on their own when looted or after a refit.
export const kits: Record<string, { plan: string; support: [string, string] }> = {
  docklands_pass: {
    plan: 'Breach HQ every turn for an extra card. If Jinteki piles ice on HQ, Tailgate gets cheaper and lets you see two more.',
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
    plan: 'Install Conduit for 1 credit with Rigging Up. Run from it repeatedly to dig deeper into R&D before Jinteki purges the virus counters.',
    support: ['rigging_up', 'jailbreak'],
  },
  jeitinho: {
    plan: 'Make successful runs on all three centrals in one turn to score Jeitinho. Score all three copies to win, using S-Dobrado to slip past ice.',
    support: ['s_dobrado', 'dreamnet'],
  },
}

export function kitCards(signature: string, loot: string[], focus = signature): Record<string, number> {
  const [first, second] = kits[focus].support
  const cards = {
    sure_gamble: 3, vrcation: 2, clean_getaway: 3, mutual_favor: 2,
    daily_casts: 3, dzmz_optimizer: 1, carmen: 2, unity: 2, cleaver: 2,
    [first]: 2, [second]: 2,
    [signature]: 2, [loot[0] ?? 'side_hustle']: 2, [loot[1] ?? 'verbal_plasticity']: 2,
  }
  // All three copies are necessary for the alternate victory, even as loot.
  if (cards.jeitinho) {
    cards.daily_casts--
    cards.jeitinho++
  }
  return cards
}
