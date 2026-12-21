import { msg, type Message } from '../../engine/messages.ts'
import { baseDesign } from '../../reboot.ts'

// Short reminders for the banner. Inspection retains the full printed rules.
// Reboot patches share the reminder unless the active effect changes.
const rules: Record<string, [Message, Message]> = {
  another_day_another_paycheck: [msg('Agenda stolen'), msg('Trace 0 · Evade for credits')],
  cerebral_static: [msg('Runner identity'), msg('Loses printed abilities')],
  clones_are_not_people: [msg('Agenda scored'), msg('Score this for 1 point')],
  corporate_grant: [msg('First Runner install each turn'), msg('Corp loses 1₡')],
  corporate_scandal: [msg('Corp'), msg('+1 bad publicity')],
  death_and_taxes: [msg('Runner installs or trashes in play'), msg('Corp may gain 1₡')],
  defective_brainchips: [msg('First core damage each turn'), msg('+1 damage')],
  door_to_door: [msg('Runner turn begins'), msg('Trace 1 · Tag or meat damage')],
  employee_strike: [msg('Corp identity'), msg('Loses printed abilities')],
  enforced_curfew: [msg('Runner'), msg('−1 hand size')],
  enhanced_login_protocol: [msg('First basic run each turn'), msg('Costs 1 extra click')],
  freedom_through_equality: [msg('Agenda stolen'), msg('Score this for 1 point')],
  government_investigations: [msg('Secret bids'), msg('No 2₡ bids')],
  hacktivist_meeting: [msg('Rez non-ice'), msg('Trash 1 random HQ card')],
  housekeeping: [msg('First Runner install each turn'), msg('Trash 1 grip card')],
  interdiction: [msg('Runner turn'), msg('Can’t rez non-ice')],
  itinerant_protesters: [msg('Each bad publicity'), msg('−1 Corp hand size')],
  kill_switch: [msg('Agenda accessed or scored'), msg('Trace 3 · 1 core damage')],
  lag_time: [msg('All ice'), msg('+1 strength')],
  manhunt: [msg('First success each turn'), msg('Trace 2 · 1 tag')],
  media_blitz: [msg('Copy agenda text'), msg('Runner score area')],
  net_celebrity: [msg('During runs'), msg('1 recurring credit')],
  paywall_implementation: [msg('Successful run'), msg('Corp gains 1₡')],
  predictive_algorithm: [msg('Steal an agenda'), msg('Pay {0}₡ extra', 2)],
  rolling_brownout: [msg('Events & operations cost +1₡'), msg('First event/turn · Corp +1₡')],
  rumor_mill: [msg('Unique non-region assets & upgrades'), msg('Lose printed abilities')],
  scarcity_of_resources: [msg('Install a resource'), msg('Pay {0}₡ extra', 2)],
  scrubbed: [msg('First ice encountered each turn'), msg('−2 strength this run')],
  service_outage: [msg('First run on Runner turn'), msg('Pay {0}₡ extra', 1)],
  surveillance_sweep: [msg('Run traces'), msg('Runner spends first')],
  system_outage: [msg('Corp draws again this turn'), msg('Corp loses 1₡')],
  system_seizure: [msg('First breaker boosted each turn'), msg('Boosts last all run')],
  targeted_marketing: [msg('Play or install · Corp +10₡'), msg('Name a card')],
  traffic_jam: [msg('Each Corp-scored copy'), msg('Needs +1 advancement')],
  unscheduled_maintenance: [msg('Corp installs'), msg('Max 1 ice per turn')],
  reboot_on_the_trail: [msg('First central success each turn'), msg('Load 1₡ · Flip at 3')],
  reboot_double_down: [msg('Score · Per advancement'), msg('Corp +1₡ · Runner −1₡')],
  reboot_downsizing: [msg('Advance or purge'), msg('Corp loses 1₡')],
  reboot_moment_of_truth: [msg('Agenda stolen'), msg('Gain 7₡ and trash this')],
  reboot_predictive_algorithm: [msg('Steal an agenda'), msg('Pay {0}₡ extra', 3)],
}

export function currentRule(id: string) {
  return rules[id] ?? rules[baseDesign(id)]
}
