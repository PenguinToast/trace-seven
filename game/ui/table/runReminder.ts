import { cards } from '../../catalog.ts'
import { programRunEffects } from '../../engine/gameplayMessages.ts'
import { cardName, joinMessages, msg, serverName, type Message } from '../../engine/messages.ts'
import type { Face, View } from '../../types.ts'

// Short reminders of the printed ability, not predictions of what will
// resolve. Full text is available on the ribbon. Never infer a source or
// its counters from a different installed copy or the total run credits.
const reminders: Record<string, Message> = {
  alarm_clock: msg('First ice · May spend 2 clicks to bypass'),
  always_have_a_backup_plan: msg('Failed first run · May retry with a bypass'),
  bahia_bands: msg('On success, choose 2 rewards'),
  baker: programRunEffects.baker,
  beatriz_friere_gonzalez: msg('On HQ success, breach R&D · Access +1'),
  beta_build: msg('At run end, return the new program to the stack if still installed'),
  bravado: msg('At run end, gain 6₡ plus 1₡ per ice passed'),
  burner: msg('Instead of breaching HQ, reveal 3 · Move 2 to R&D'),
  charm_offensive: msg('At run end, may trash a rezzed copy of a card accessed'),
  chastushka: msg('Instead of breaching HQ, sabotage 4'),
  clean_getaway: msg('On success, gain 6₡'),
  direct_access: msg('Both identities lose their abilities'),
  eru_ayase_pessoa: msg('On Archives success, breach R&D'),
  eye_for_an_eye: msg('On HQ success, take 1 tag · Access +1'),
  finality: msg('On R&D breach, access +3'),
  hannah_wheels_pilintra: msg('Regain 1 click · If unsuccessful, take 1 tag'),
  illumination: msg('On R&D success, install up to 3 · Pay 1₡ less each'),
  into_the_depths: msg('On success, choose a reward for each ice passed'),
  jailbreak: msg('On success, draw 1 · On breach, access +1'),
  joy_ride: msg('On R&D success, draw 5'),
  katorga_breakout: msg('On success, return 1 card from heap to grip'),
  khusyuk: msg('Instead of breaching R&D, name a cost to find 1 card'),
  kompromat: msg('On success, Corp must derez ice or take 1 bad publicity'),
  light_the_fire: msg('Root cards lose abilities · Trash them on success'),
  maintenance_access: msg('Approach HQ instead of Archives'),
  pinhole_threading: msg('Access 1 in another root · Cannot steal or trash agendas'),
  privileged_access: msg('Instead of breaching Archives, take 1 tag · May install from heap'),
  raindrops_cut_stone: msg('At run end, draw 1 per power counter · Gain 3₡'),
  red_team: msg('On success, take 3₡ from {0}', cardName(cards.red_team)),
  s_dobrado: msg('Bypass the first ice you encounter'),
  shred: msg('First Corp stop · Reveal and trash 1 random HQ card per root card or the run continues'),
  spree: msg('Spend power counters to host trojans on ice'),
  stargate: programRunEffects.stargate,
  tailgate: msg('On HQ breach, access +2'),
  take_a_dive: msg('On success after a subroutine resolves, Corp takes 1 bad publicity'),
  transfer_of_wealth: msg('On HQ success, take 1 tag · Corp loses up to 3₡ · Gain double'),
  tread_lightly: msg('Ice costs 3₡ more to rez'),
  window_of_opportunity: msg('Derez 1 ice · Corp may rez it for free at run end'),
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

export function runReminder(v: View, { id, uid, virusAccess }: NonNullable<View['runSource']>, face = runSourceFace(v, uid)): Message | undefined {
  const replacement = v.run?.replacement
  if (replacement?.source.uid === uid) {
    const { target, total } = replacement
    if (target) {
      const site = v.servers.find(s => s.id === target)?.label
      if (site) {
        const breach = msg('Breach {0} instead', serverName(site))
        return total && total > 1 ? joinMessages([breach, msg('{0} accesses', total)]) : breach
      }
    }
    if (id === 'cataloguer') return msg('Reorder R&D instead of breaching it')
    if (id === 'pinhole_threading') return msg('Instead, access 1 in another root · Can’t steal or trash agendas')
  }
  if (id === 'conduit') {
    if (virusAccess == null && !face) return
    // Old replay frames only disclosed counters on the source itself.
    const n = virusAccess ?? face?.counters?.virus ?? 0
    if (v.run?.phase === 'run-end') return msg('When a successful R&D run ends, may add 1 virus')
    return n ? msg('On R&D breach, access +{0} from virus counters', n)
      : msg('No bonus access yet · May add 1 virus when a successful R&D run ends')
  }
  // The first encounter has already been counted while its optional
  // bypass is still being offered. Keep that price visible until answered.
  const resolving = v.focus?.uid === uid || v.reaction?.source === id
  switch (id) {
    case 'alarm_clock':
      return face?.runLimits?.[0]?.used && !resolving ? msg('No further bypass this run') : reminders[id]
    case 's_dobrado': {
      const [first, second] = face?.runLimits ?? []
      if (!first?.used) return reminders[id]
      return second && (!second.used || resolving) ? msg('Second encounter · May spend 1 click to bypass') : msg('No further bypass this run')
    }
    case 'baker':
    case 'maintenance_access':
      if (!v.run || v.run.server === 'archives') return reminders[id]
      return v.servers.find(s => s.id === v.run?.server)?.ice.length
        ? msg('Redirected from Archives · Already past the ice') : msg('Redirected from Archives')
    case 'shred':
      if (v.run?.preventedStop) return msg('First stop prevented · {0} won’t apply again this run', cardName(cards.shred))
      return reminders[id]
    case 'bahia_bands': {
      const held = face?.counters?.credit
      if (held) return msg('{0}₡ left for trash costs this run', held)
      return v.run?.phase === 'breach' || v.run?.phase === 'run-end' ? undefined : reminders[id]
    }
    case 'into_the_depths':
      return v.run?.phase === 'breach' || v.run?.phase === 'run-end' ? undefined : reminders[id]
    case 'overclock':
    case 'concerto':
    case 'debbie_downtown_moreira':
    case 'aircheck':
    case 'trick_shot': {
      if (!v.run && id === 'overclock') return msg('{0}₡ to spend during this run', 5)
      if (!face && !v.runSource && id === 'aircheck') return msg('{0}₡ hosted · Credit pool locked', 4)
      if (!face && !v.runSource && id === 'trick_shot') return msg('{0}₡ hosted · On success, load 2₡ and access +1', 4)
      if (!face) return
      const credits = face.counters?.credit ?? 0
      if (id === 'aircheck') return msg('{0}₡ hosted · Credit pool locked', credits)
      if (id === 'trick_shot' && v.run?.server === 'rd')
        return msg('{0}₡ hosted · On success, load 2₡ and access +1', credits)
      return msg('{0}₡ to spend during this run', credits)
    }
    default:
      return reminders[id]
  }
}
