/**
 * Legal Open run-end orders through the next priority or a terminal steal.
 * Private oracle JSONL, fixed shuffles, both seats on manual timing.
 *
 * node --experimental-strip-types bench/rust/run_end_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import type { View } from '../../types.ts'
import { trace } from './oracle.ts'
import { probe as play } from './play_probe.ts'

const shot = 'trick_shot', air = 'aircheck', retry = 'always_have_a_backup_plan'
const amaze = 'amaze_amusements', mine = 'regolith_mining_license', send = 'send_a_message'
const arissana = 'arissana_rocha_nahu_street_artist', zahya = 'zahya_sadeghi_versatile_smuggler'
const compact = { tensors: true, liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }
type Plan = {
  event: typeof shot | typeof air | typeof retry
  grid?: 'active' | 'trash'
  before?: string
  decline?: boolean
  victory?: boolean
  inner?: boolean
}

export const scenarios = {
  // Keep the remote and first access fixed while changing reaction order.
  active: { event: shot, grid: 'active' },
  decline: { event: shot, grid: 'active', decline: true },
  persistent: { event: shot, grid: 'trash' },
  zahyaFirst: { event: shot, before: zahya },
  conduitFirst: { event: shot, before: 'conduit' },
  locked: { event: air, grid: 'active' },
  victory: { event: shot, victory: true },
  // Mayfly is installed during the first run. Backup Plan can bypass the
  // Palisade that ended it. The inner Whitespace can still stop the retry.
  retry: { event: retry },
  inner: { event: retry, inner: true },
  trashFirst: { event: retry, before: arissana },
  skip: { event: retry, decline: true },
} satisfies Record<string, Plan>

function pair(event: string): [Deck, Deck] {
  const { seamless_launch, ...corpCards } = decks.built.cards
  const { unity, telework_contract, ...runnerCards } = decks.conduit.cards
  const corp: Deck = {
    ...decks.built, format: 'open', cards: { ...corpCards, tithe: 3, amaze_amusements: 2 },
  }
  const runner: Deck = event === retry ? {
    name: 'Temporary install', identity: arissana, format: 'open', side: 'runner',
    cards: {
      aircheck: 3, azimat: 3, beta_build: 3, propeller: 3, unity: 3, nanuq: 3, coalescence: 3,
      conduit: 3, cordyceps: 3, creative_commission: 3, always_have_a_backup_plan: 3,
      sure_gamble: 3, mantle: 3, simulchip: 3, mayfly: 3,
    },
  } : { ...decks.conduit, format: 'open', cards: { ...runnerCards, mayfly: 3, [event]: 2 } }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid run-end registration')
  return [corp, runner]
}

function policy(plan: Plan) {
  const backup = plan.event === retry
  const corp = backup ? plan.inner ? ['whitespace', 'palisade'] : ['palisade']
    : plan.victory ? [send] : [amaze, mine]
  const runner = backup ? [retry] : ['conduit', plan.event]
  let first = plan.before
  return ({ side, phase, actions, focus, run, funding }: View) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const id = (side === 'corp' ? corp : runner).shift()
      if (!id) return find('credit')
      const destination = side === 'runner' ? undefined : backup ? 'archives' : id === amaze ? 'rd' : 'new'
      return find('play', id, destination)
    }
    if (side === 'corp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && (a.id === amaze ? !!plan.grid : backup))
      if (rez >= 0) return rez
    }
    if (backup && find('ability', arissana) >= 0) return find('ability', arissana)
    if (phase === 'access') {
      const steal = actions.findIndex(a => a.access === 'steal')
      if (steal >= 0) return steal
      const trash = focus?.id === mine || focus?.id === amaze && plan.grid === 'trash'
      return actions.findIndex(a => a.access === (trash ? 'trash' : 'leave'))
    }
    if (funding) return actions.length - 1
    if (phase === 'choice') {
      if (actions[0].trigger === 'runEnd') {
        const preferred = first ?? plan.event
        first = undefined
        return Math.max(0, actions.findIndex(a => a.id === preferred))
      }
      if (actions[0].pickPurpose === 'access') return 0
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      if (focus?.id === arissana) return actions.findIndex(a => a.id === 'mayfly')
      const site = run ? 'remote1' : backup ? 'archives' : 'rd'
      if (actions[0].pickPurpose === 'run') return actions.findIndex(a => a.mode === site)
      return actions.findIndex(a => a.answer === !(focus?.id === plan.event && plan.decline))
    }
    return find('continue')
  }
}

export function probe(plan: Plan) {
  const index = plan.victory ? 4302 : plan.event === shot ? 5775 : plan.event === air ? 204 : 148
  const spec = { seed: 'nest-e83', index, mode: 'policy' as const, limit: 112 }
  const lists = pair(plan.event), choose = policy(plan), picks: number[] = []
  let started = false
  for (const row of trace(lists, spec, v => {
    const i = choose(v)
    if (!v.actions[i]) throw Error('No scripted choice at ' + picks.length + ': ' + JSON.stringify(v.actions))
    picks.push(i)
    return i
  })) {
    if (row.type === 'step' && row.actions[row.choice].id === plan.event) started = true
    const terminal = row.type === 'end' && row.winner
    const returned = row.type === 'step' && started && row.phase === 'response' && !row.view.run
    if (!terminal && !returned) continue
    let i = 0
    return Array.from(trace(lists, { ...spec, ...compact, limit: picks.length }, () => picks[i++]))
  }
  throw Error('Missing finish for ' + plan.event)
}

// Reuse the legal action scripts and shuffles from the event probe, then
// replay the choices with the same compact profile as the order cases.
function eventEnd(id: string) {
  const { rows, blocked, boundary } = play(id)
  const game = rows[0]
  if (blocked || boundary < 0 || game?.type !== 'game' || !game.seed.endsWith('/' + game.index))
    throw Error('Missing play resolution for ' + id)
  const choices = rows.flatMap(r => r.type === 'step' ? [r.choice] : [])
  let i = 0
  return Array.from(trace([game.corp, game.runner], {
    seed: game.seed.slice(0, game.seed.lastIndexOf('/')), index: game.index,
    mode: 'policy', limit: choices.length, ...compact,
  }, () => choices[i++]))
}

// Each shuffle reaches the first normal response after the named listener.
// Sable's mark is HQ in the Bounty case. Finality gives Amelia four accesses.
const installed = [
  { rig: 'mayfly', deal: 6, limit: 43 },
  { rig: 'boomerang', deal: 5, limit: 44 },
  { rig: 'hannah_wheels_pilintra', deal: 29, limit: 36 },
  { rig: 'info_bounty', deal: 1, limit: 36 },
  { rig: 'amelia_earhart', deal: 7, limit: 39 },
]
function installedEnd({ rig, deal: index, limit }: typeof installed[number]) {
  const corp: Deck = { ...decks.built, format: 'open' }
  const runner: Deck = {
    name: 'Run timing', format: 'open', side: 'runner', identity: 'nyusha_sable_sintashta_symphonic_prodigy',
    cards: Object.fromEntries([...installed.map(e => e.rig), 'finality', retry, 'blueberry_diesel',
      'afterimage', 'baker', 'backstitching', 'bukhgalter', 'carmen', 'cezve', 'cats_cradle'].map(id => [id, 3])),
  }
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid installed run-end registrations')
  const ice = rig === 'mayfly' || rig === 'boomerang', hannah = rig === 'hannah_wheels_pilintra'
  let setup = true, install = true, pump = rig === 'mayfly', broken = false
  const rows = Array.from(trace([corp, runner], { seed: 'finish', mode: 'policy', index, limit, ...compact },
    ({ actions, phase, side }) => {
      const find = (kind: string, id?: string, server?: string) => actions.findIndex(a =>
        a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
      if (actions.length === 1) return 0
      if (phase === 'mulligan') return find('keep')
      if (phase === 'action' && side === 'corp') {
        if (setup && (ice || hannah)) {
          setup = false
          return ice ? find('play', 'palisade', 'hq') : find('play', mine, 'new')
        }
        return find('credit')
      }
      if (phase === 'action') {
        if (install) {
          install = false
          return find('play', rig)
        }
        if (hannah) return find('ability', rig)
        return rig === 'amelia_earhart' ? find('play', 'finality') : find('run', undefined, 'hq')
      }
      if (side === 'corp' && find('rez', 'palisade') >= 0) return find('rez', 'palisade')
      if (phase === 'choice') return 0
      if (phase === 'access') return actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
      if (phase === 'encounter-ice' && side === 'runner' && !broken) {
        if (pump) {
          pump = false
          return actions.findIndex(a => a.dynamic === 'pump')
        }
        broken = true
        return actions.findIndex(a => a.id === rig && a.dynamic !== 'pump')
      }
      return find('continue')
    }))
  const last = rows.at(-2)
  if (last?.type !== 'step' || last.view.run || last.phase !== 'response')
    throw Error('Missing response after ' + rig)
  return rows
}

// Hosting removes the rezzed upgrade from this remote without trashing it.
// The subsequent steal must not revive its run-end ability.
export function hostedEnd() {
  const corp = [amaze, 'offworld_office']
  return Array.from(trace(pair('cupellation'), { seed: 'nest-e83', index: 19, mode: 'policy', limit: 40, ...compact },
    ({ actions, phase, side, rig }) => {
      const find = (kind: string, id?: string, server?: string) =>
        actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
      if (actions.length === 1) return 0
      if (phase === 'mulligan') return find('keep')
      if (phase === 'action') {
        if (side === 'runner') return rig.length ? find('run', undefined, 'remote1') : find('play', 'cupellation')
        const id = corp.shift()
        return id ? find('play', id, id === amaze ? 'new' : 'remote1') : find('credit')
      }
      if (phase === 'approach-server' && find('rez', amaze) >= 0) return find('rez', amaze)
      if (phase === 'access') return actions.findIndex(a => a.accessSource === 'cupellation')
      if (actions[0].pickPurpose === 'access') return find('choice', amaze)
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      return find('continue')
    }))
}

const events = ['beta_build', 'bravado', 'charm_offensive', 'kompromat', 'raindrops_cut_stone', 'window_of_opportunity']
const cases = [...Object.values(scenarios), ...events.map(id => ({ play: id })), ...installed, { host: 'cupellation' }]
export const check = reactionCases(cases, plan => 'host' in plan ? hostedEnd() : 'rig' in plan ? installedEnd(plan)
  : 'play' in plan ? eventEnd(plan.play) : probe(plan), true)
if (import.meta.main) runCases(check)
