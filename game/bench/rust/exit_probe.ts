/**
 * Open registrations exercising approach and encounter end, including a
 * forced end, a bypass and a replacement at the same position.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/exit_probe.ts --listeners [--case N] [--verify EXE]
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const baklan = 'baklan_bochkin'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const mitra = 'mitra_aman', seeker = 'knowledge_seeker', cloud = 'cloud_eater', dragon = 'gamedragon_pro'
const bypass = 's_dobrado', hedge = 'hedge_fund', wall = 'palisade'
const corp: Deck = {
  name: 'Approach', identity: 'hyoubu_institute_absolute_clarity', side: 'corp', format: 'open',
  cards: triples('send_a_message', 'offworld_office', 'orbital_superiority', hedge, mitra, seeker,
    cloud, wall, 'tithe', 'flyswatter', 'csr_campaign', 'petty_cash', 'regolith_mining_license',
    'whitespace', 'lamplighter'),
}
const runner: Deck = {
  name: 'Retain boosts', identity: 'tao_salonga_telepresence_magician', side: 'runner', format: 'open',
  cards: { [baklan]: 2, daily_casts: 1, ...triples('euler', dragon, bypass, 'aircheck', 'aniccam', 'azimat',
    'basilar_synthgland_2kvj', 'beatriz_friere_gonzalez', 'beta_build', 'burner', 'cataloguer',
    'chromatophores', 'coalescence', 'conduit') },
}

const pump = ['credit', 'euler', dragon, 'hq']
const entry = { deal: 5, first: [seeker, mitra], runner: pump, limit: 49 }
const skip = { deal: 99, first: [hedge, cloud], runner: ['euler', bypass], limit: 41 }

const plans = [
  { route: 'end', ...entry }, { route: 'break', ...entry }, { route: 'swap', ...entry },
  // The second bypass, on a later turn, still fires the listener but skips the choice.
  { route: 'tags', ...skip, runner: [...skip.runner, 'credit', 'credit', bypass], limit: 79 },
  { route: 'trash', ...skip }, { route: 'net', ...skip },
  { route: 'purge', ...entry, runner: ['hq', 'hq', 'hq'], limit: 64 },
  { route: 'derez', deal: 32, first: ['whitespace'], runner: ['credit', 'euler', dragon, baklan, 'credit', 'credit', 'hq'], limit: 88 },
] as const

function probe({ route, deal: index, limit, first, runner: sequence }: typeof plans[number]) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid ice or hardware registrations')
  const c = [...first], r = [...sequence]
  let pumps = 0
  return Array.from(trace([corp, runner], {
    seed: 'exit', index, mode: 'policy', limit, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ actions, phase, side, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const next = (side === 'corp' ? c : r).shift() ?? 'credit'
      if (next === 'credit') return find(next)
      if (next === 'hq') return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === 'hq'))
    }
    if (phase === 'movement' && find('jack-out') >= 0) return find('jack-out')
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'run') return actions.findIndex(a => a.mode === 'hq')
      if (focus?.id === mitra) return actions.findIndex(a => a.answer === (route === 'swap'))
      if (focus?.id === dragon) return actions.findIndex(a => a.id === 'euler')
      if (focus?.id === cloud) return actions.findIndex(a => a.mode === route)
      if (route === 'swap') return actions.findIndex(a => a.id === wall)
      if (focus?.id === seeker || focus?.id === baklan || actions[0].pickPurpose === 'discard') return 0
    }
    if (phase === 'encounter-ice' && side === 'runner') {
      if (route === 'break') {
        const i = actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
        if (i >= 0) return i
      }
      if (route === 'derez' && pumps === 1 && actions.some(a => a.id === baklan)) return actions.findIndex(a => a.id === baklan)
      if (route === 'end' && pumps === 0 || route === 'derez' && pumps < 2) {
        pumps++
        return actions.findIndex(a => a.dynamic === 'pump')
      }
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id && [mitra, seeker, cloud, wall, 'whitespace'].includes(a.id))
    return rez >= 0 ? rez : find('continue')
  }))
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
