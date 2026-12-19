/** Access a root after passing the same ice. The encounter inside
 * the access may itself suspend on damage, an optional draw or a trash.
 * node --experimental-strip-types bench/rust/access_encounter_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const unsmiling = 'unsmiling_tsarevna', grid = 'zato_city_grid', fly = 'flywheel'
const pair: [Deck, Deck] = [
  { name: 'Access', identity: 'weyland_consortium_built_to_last', side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    ganked: 3, [unsmiling]: 3, [grid]: 3, [fly]: 3, envelopment: 3, event_horizon: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'Grip', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open', cards: {
    the_twinning: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]
const seed = 'access-encounter'

const moves = ['decline', 'recoverFirst', 'recoverLast', 'recoverThenInstall', 'viaHq',
  'original', 'twin', 'trash', 'include', 'exclude', 'hand', 'top', 'bottom', 'shuffle'] as const
type Move = typeof moves[number]
type Plan = { ice: string, draw: boolean, trash?: number } | { move: Move }
export const plans: Plan[] = [false, true].flatMap(draw => [
  { ice: unsmiling, draw }, { ice: fly, draw }, { ice: fly, draw, trash: 0 }, { ice: fly, draw, trash: 1 },
])
plans.push(...moves.map(move => ({ move })))

// Ganked! trashes itself, then forces an encounter. Drafter can take an
// earlier pending Archives card, the accessed copy itself, or a different
// copy in HQ. Only returning the accessed copy to its original zone resumes
// the first access. Lethe exercises the same rule for either end of R&D.
function movedAccess(move: Move) {
  const shuffle = move === 'shuffle'
  const server = move === 'hand' ? 'hq' : move === 'top' || move === 'bottom' || shuffle ? 'rd' : 'archives'
  const ice = shuffle ? 'sleipnir' : server === 'rd' ? 'lethe' : 'drafter'
  const cards = Object.fromEntries(Object.entries(pair[0].cards).map(([k, n]) => [k === unsmiling ? ice : k, n]))
  const decks: [Deck, Deck] = [{ ...pair[0], cards }, pair[1]]
  if (shuffle) {
    // Break only Sleipnir's end-the-run row on each encounter. The
    // recovered piece must follow the shuffle, even among other copies.
    const ids: Record<string, string> = { the_twinning: 'bukhgalter', bukhgalter: 'euler' }
    decks[1] = { ...pair[1], cards: Object.fromEntries(Object.entries(pair[1].cards).map(([k, n]) => [ids[k] ?? k, n])) }
  }
  if (!canPair(...decks) || decks.some(deck => validate(deck).length)) throw Error('Invalid recovery registration')
  const twins = move === 'original' || move === 'twin'
  const index = twins ? 555 : shuffle ? 17 : server === 'rd' ? 42 : 25
  const setup = server === 'archives' ? ['hedge_fund', 'ganked', ice] : ice === 'lethe' ? ['hedge_fund', ice] : [ice]
  const recover = move === 'recoverFirst' || move === 'recoverThenInstall' ? 'hedge_fund'
    : move === 'recoverLast' || move === 'viaHq' || move === 'hand' ? 'ganked' : undefined
  const install = server === 'archives' && !['decline', 'recoverFirst', 'recoverLast'].includes(move)
  const include = move === 'include' || move === 'exclude'
  let forced = false, resumed = false, installed = 0, offered = false, clicks = 0, broken = false
  const picks: number[] = []
  const spec = { seed, index, mode: 'policy' as const, limit: 70 }
  const game = trace(decks, spec, ({ actions, phase, side, focus, accessing, corp }) => {
    let i = 0
    if (phase === 'access' && accessing?.index === 1 && focus?.id === 'ganked') resumed = true
    if (actions.length > 1) {
      const a = actions[0]
      if (phase === 'mulligan') i = actions.findIndex(x => x.kind === 'keep')
      else if (phase === 'action') {
        if (side === 'runner' && shuffle && clicks++ < 2)
          i = actions.findIndex(x => clicks === 1 ? x.kind === 'play' && x.id === 'euler' : x.kind === 'credit')
        else if (side === 'runner') i = actions.findIndex(x => x.kind === 'run' && x.server === server)
        else {
          const id = setup[installed++]
          i = actions.findIndex(x => id ? x.kind === 'play' && x.id === id && (!x.server || x.server === server)
            : x.kind === 'credit')
        }
      } else if (phase === 'access') i = actions.findIndex(x => x.access === (move === 'trash' ? 'trash' : 'leave'))
      else if (phase === 'encounter-ice' && shuffle && side === 'runner' && !broken) {
        i = actions.findIndex(x => x.breakCount === 1)
        if (i < 0) i = actions.findIndex(x => x.dynamic === 'pump')
      } else if (phase === 'choice') {
        if (side === 'runner') {
          if (a.subIndex !== undefined) {
            broken = true
            i = actions.findIndex(x => x.subIndex === 2)
          } else if (a.answer !== undefined) i = actions.findIndex(x => x.answer === (move !== 'exclude'))
        } else if (a.server) i = actions.findIndex(x => x.server === (include ? 'archives' : 'hq'))
        else if (focus?.id === 'ganked' && !forced) {
          forced = true
          broken = false
          i = actions.findIndex(x => x.id === ice)
        } else if (a.pickPurpose === 'draw') i = actions.findIndex(x => x.answer === false)
        else if (forced && a.pickPurpose === 'recycle') i = actions.findIndex(x => x.id === 'ganked')
        else if (forced && ice === 'lethe') {
          i = a.kind === 'select' ? actions.findIndex(x => x.id === 'ganked') : Number(move === 'bottom')
        } else if (forced && a.pickPurpose === 'recover' && recover) i = actions.findIndex(x => x.id === recover)
        else if (forced && a.pickPurpose === 'install' && install) {
          const copies = actions.filter(x => x.id === 'ganked')
          if (twins && copies.length !== 2) throw Error('Expected two physical copies')
          offered = true
          const hand = move === 'viaHq' || move === 'twin'
          i = actions.findIndex(x => x.id === 'ganked' && corp.hand.some(p => p.uid === x.card) === hand)
        } else i = actions.findIndex(x => x.mode === 'decline')
      } else {
        i = actions.findIndex(x => x.kind === 'rez' && x.id === ice)
        if (i < 0) i = actions.findIndex(x => x.kind === 'continue')
      }
    }
    if (i < 0) throw Error('Unexpected ' + phase + ' during ' + move)
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!forced || row.type !== 'step' || row.phase !== 'response') continue
    if (offered !== install || resumed !== (server !== 'archives' || (install && move !== 'twin')))
      throw Error('Wrong access resumed after ' + move)
    let i = 0
    return Array.from(trace(decks, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, accessLinks: true, currentLinks: true }, () => picks[i++]))
  }
  throw Error('Missing response after ' + move)
}

export function probe(plan: Plan) {
  if ('move' in plan) return movedAccess(plan.move)
  const { ice, draw, trash } = plan
  if (!canPair(...pair) || pair.some(deck => validate(deck).length)) throw Error('Invalid encounter registration')
  const spec = { seed, index: ice === unsmiling ? 4 : 69, mode: 'policy' as const, limit: 90 }
  const setup = ice === fly ? ['ganked', grid, ice] : ['ganked', ice]
  const picks: number[] = []
  let installed = 0, running = false, forced = false, detached = false, asked = 0, returned = false
  const game = trace(pair, spec, ({ actions, phase, side, focus }) => {
    let i = 0
    if (phase === 'access' && focus?.id === grid && forced) returned = true
    if (actions.length > 1) {
      if (phase === 'mulligan') i = actions.findIndex(a => a.kind === 'keep')
      else if (phase === 'action') {
        if (side === 'runner') {
          running = true
          i = actions.findIndex(a => a.kind === 'run' && a.server === 'remote1')
        } else if (installed < setup.length) {
          const server = installed ? 'remote1' : 'new', next = setup[installed++]
          i = actions.findIndex(a => a.kind === 'play' && a.id === next && a.server === server)
        } else i = actions.findIndex(a => a.kind === 'credit')
      } else if (phase === 'choice') {
        if (side === 'runner') i = actions.findIndex(a => a.id === 'ganked')
        else if (focus?.id === 'ganked') {
          forced = true
          i = actions.findIndex(a => a.id === ice)
        } else if (focus?.id === ice) {
          if (forced) asked++
          i = actions.findIndex(a => a.answer === (forced && draw))
        } else if (focus?.id === grid && running) {
          if (actions.some(a => a.answer !== undefined)) {
            detached = forced && trash !== undefined
            i = actions.findIndex(a => a.answer === detached)
          } else i = forced ? trash ?? 0 : 0
        } else i = actions.findIndex(a => a.mode === 'decline')
      } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave')
      else {
        i = actions.findIndex(a => a.kind === 'rez' && !!a.id && setup.includes(a.id))
        if (i < 0) i = actions.findIndex(a => a.kind === 'continue')
      }
    }
    if (i < 0) throw Error('Unexpected ' + phase + ' during forced encounter setup')
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!running || row.type !== 'step' || row.phase !== 'response') continue
    if (!forced || detached !== (trash !== undefined) || returned !== (ice === fly) ||
        asked !== (ice === fly && !detached ? 2 : 1)) throw Error('Interrupted access did not resume as expected')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing response after access')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
