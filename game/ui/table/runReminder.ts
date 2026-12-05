import type { Face, View } from '../../types.ts'

// Short reminders of the printed ability, not predictions of what will
// resolve. Full text is available on the ribbon. Never infer a source or
// its counters from a different installed copy or the total run credits.
const reminders: Record<string, string> = {
  alarm_clock: 'First ice · May spend 2 clicks to bypass',
  always_have_a_backup_plan: 'Failed first run · May retry with a bypass',
  bahia_bands: 'On success, choose 2 rewards',
  baker: 'At Archives, may pay 1 stealth ₡ to switch to HQ or R&D',
  beatriz_friere_gonzalez: 'On HQ success, breach R&D · Access +1',
  beta_build: 'At run end, return the new program to the stack if still installed',
  bravado: 'At run end, gain 6₡ plus 1₡ per ice passed',
  burner: 'Instead of breaching HQ, reveal 3 · Move 2 to R&D',
  charm_offensive: 'At run end, may trash a rezzed copy of a card accessed',
  chastushka: 'Instead of breaching HQ, sabotage 4',
  clean_getaway: 'On success, gain 6₡',
  direct_access: 'Both identities lose their abilities',
  eru_ayase_pessoa: 'On Archives success, breach R&D',
  eye_for_an_eye: 'On HQ success, take 1 tag · Access +1',
  finality: 'On R&D breach, access +3',
  hannah_wheels_pilintra: 'Regain 1 click · If unsuccessful, take 1 tag',
  illumination: 'On R&D success, install up to 3 · Pay 1₡ less each',
  into_the_depths: 'On success, choose a reward for each ice passed',
  jailbreak: 'On success, draw 1 · On breach, access +1',
  joy_ride: 'On R&D success, draw 5',
  katorga_breakout: 'On success, return 1 card from heap to grip',
  khusyuk: 'Instead of breaching R&D, name a cost to find 1 card',
  kompromat: 'On success, Corp must derez ice or take 1 bad publicity',
  light_the_fire: 'Root cards lose abilities · Trash them on success',
  maintenance_access: 'Approach HQ instead of Archives',
  pinhole_threading: 'Access 1 in another root · Cannot steal or trash agendas',
  privileged_access: 'Instead of breaching Archives, take 1 tag · May install from heap',
  raindrops_cut_stone: 'At run end, draw 1 per power counter · Gain 3₡',
  red_team: 'On success, take 3₡ from Red Team',
  s_dobrado: 'Bypass the first ice you encounter',
  shred: 'First Corp stop · Reveal and trash 1 random HQ card per root card or the run continues',
  spree: 'Spend power counters to host trojans on ice',
  stargate: 'Instead of breaching R&D, reveal 3 · Trash 1',
  tailgate: 'On HQ breach, access +2',
  take_a_dive: 'On success after a subroutine resolves, Corp takes 1 bad publicity',
  transfer_of_wealth: 'On HQ success, take 1 tag · Corp loses up to 3₡ · Gain double',
  tread_lightly: 'Ice costs 3₡ more to rez',
  window_of_opportunity: 'Derez 1 ice · Corp may rez it for free at run end',
}

function installed(cards: Face[], uid: string): Face | undefined {
  for (const f of cards) {
    if (f.uid === uid) return f
    const child = f.hosted && installed(f.hosted, uid)
    if (child) return child
  }
}

export function runSourceFace(v: View, uid: string) {
  return installed(v.rig, uid) ?? v.runner.other.find(f => f.uid === uid)
}

export function runReminder(v: View, { id, uid }: NonNullable<View['runSource']>, face = runSourceFace(v, uid)): string | undefined {
  const replacement = v.run?.replacement
  if (replacement?.source.uid === uid) {
    const { target, total } = replacement
    if (target) {
      const site = v.servers.find(s => s.id === target)?.label
      if (site) return 'Breach ' + site + ' instead' + (total && total > 1 ? ' · ' + total + ' accesses' : '')
    }
    if (id === 'cataloguer') return 'Reorder R&D instead of breaching it'
    if (id === 'pinhole_threading') return 'Instead, access 1 in another root · Can’t steal or trash agendas'
  }
  if (id === 'conduit') {
    if (!face) return
    const n = face.counters?.virus ?? 0
    if (v.run?.phase === 'run-end') return 'When a successful R&D run ends, may add 1 virus'
    return n ? 'On R&D breach, access +' + n + ' from virus counters'
      : 'No bonus access yet · May add 1 virus when a successful R&D run ends'
  }
  // The first encounter has already been counted while its optional
  // bypass is still being offered. Keep that price visible until answered.
  const resolving = v.focus?.uid === uid || v.reaction?.source === id
  switch (id) {
    case 'alarm_clock':
      return face?.runLimits?.[0]?.used && !resolving ? 'No further bypass this run' : reminders[id]
    case 's_dobrado': {
      const [first, second] = face?.runLimits ?? []
      if (!first?.used) return reminders[id]
      return second && (!second.used || resolving) ? 'Second encounter · May spend 1 click to bypass' : 'No further bypass this run'
    }
    case 'baker':
    case 'maintenance_access':
      if (!v.run || v.run.server === 'archives') return reminders[id]
      return v.servers.find(s => s.id === v.run?.server)?.ice.length
        ? 'Redirected from Archives · Already past the ice' : 'Redirected from Archives'
    case 'shred':
      if (v.run?.preventedStop) return 'First stop prevented · Shred won’t apply again this run'
      return reminders[id]
    case 'bahia_bands': {
      const held = face?.counters?.credit
      if (held) return held + '₡ left for trash costs this run'
      return v.run?.phase === 'breach' || v.run?.phase === 'run-end' ? undefined : reminders[id]
    }
    case 'into_the_depths':
      return v.run?.phase === 'breach' || v.run?.phase === 'run-end' ? undefined : reminders[id]
    case 'overclock':
    case 'concerto':
    case 'debbie_downtown_moreira':
    case 'aircheck':
    case 'trick_shot': {
      if (!v.run && id === 'overclock') return '5₡ to spend during this run'
      if (!face && !v.runSource && id === 'aircheck') return '4₡ hosted · Credit pool locked'
      if (!face && !v.runSource && id === 'trick_shot') return '4₡ hosted · On success, load 2₡ and access +1'
      if (!face) return
      const credits = face.counters?.credit ?? 0
      if (id === 'aircheck') return credits + '₡ hosted · Credit pool locked'
      if (id === 'trick_shot' && v.run?.server === 'rd')
        return credits + '₡ hosted · On success, load 2₡ and access +1'
      return credits + '₡ to spend during this run'
    }
    default:
      return reminders[id]
  }
}
