/**
 * One legal Open prefix per turn-start listener. The order and interruption
 * probes live in turn_probe.ts. Private match/fire data is checked only
 * after replay, never consulted by the acting policy.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/turn_start_probe.ts --listeners [--case N] [--verify EXE]
 */
import { cards, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

// Print, varied registration slot, shuffle number, prefix decisions. The
// other player has a fixed neutral opening (Precision Design or Loup).
const cases: [string, number, number, number][] = [
  ['alarm_clock', 161, 2, 62],
  ['amelia_earhart', 4, 16, 187],
  ['anthill_excavation_contract', 6, 1, 46],
  ['asmund_pudlat', 54, 0, 63],
  ['au_co_the_gold_standard_in_clones', 8, 0, 10],
  ['backstitching', 4, 2, 62],
  ['balanced_coverage', 19, 1, 46],
  ['bladderwort', 12, 0, 47],
  ['botulus', 41, 0, 62],
  ['cayambe_grid', 64, 1, 46],
  ['charlotte_cacador', 118, 1, 46],
  ['clearinghouse', 183, 1, 47],
  ['climactic_showdown', 62, 0, 61],
  ['cohort_guidance_program', 8, 4, 47],
  ['cold_site_server', 241, 2, 46],
  ['csr_campaign', 142, 0, 46],
  ['daily_casts', 2, 1, 62],
  ['daily_quest', 21, 0, 46],
  ['descent', 265, 3, 71],
  ['dr_vientiane_keeling', 27, 7, 48],
  ['envelopment', 191, 0, 71],
  ['federal_fundraising', 19, 1, 46],
  ['fencer_fueno', 0, 3, 64],
  ['fermenter', 1, 0, 62],
  ['gamedragon_pro', 125, 3, 62],
  ['gaslight', 21, 2, 46],
  ['hearts_and_minds', 89, 0, 46],
  ['hoshiko_shiro_untold_protagonist', 41, 0, 94],
  ['idiosyncresis', 97, 0, 46],
  ['info_bounty', 106, 7, 62],
  ['janaina_jk_dumont_kindelan', 197, 0, 46],
  ['la_costa_grid', 2, 5, 47],
  ['luana_campos', 19, 1, 46],
  ['matryoshka', 21, 1, 62],
  ['muslihat_multifarious_marketeer', 0, 0, 26],
  ['mystic_maemi', 0, 1, 64],
  ['nico_campaign', 3, 0, 46],
  ['nihilo_agent', 21, 1, 47],
  ['nyusha_sable_sintashta_symphonic_prodigy', 5, 0, 26],
  ['open_market', 162, 2, 62],
  ['otto_campaign', 168, 1, 46],
  ['paladin_poemu', 41, 3, 62],
  ['plutus', 153, 2, 49],
  ['project_vacheron', 14, 1, 71],
  ['public_access_plaza', 33, 1, 46],
  ['public_health_portal', 171, 1, 47],
  ['read_write_share', 10, 2, 63],
  ['reaper_function', 21, 1, 46],
  ['refuge_campaign', 186, 2, 46],
  ['rezeki', 30, 1, 62],
  ['smartware_distributor', 35, 0, 62],
  ['solidarity_badge', 7, 0, 69],
  ['superdeep_borehole', 264, 0, 46],
  ['svyatogor_excavator', 6, 2, 46],
  ['the_holo_man', 19, 0, 46],
  ['the_nihilist', 42, 2, 62],
  ['time_bomb', 55, 3, 69],
  ['tranquilizer', 205, 1, 62],
  ['trickster_taka', 25, 2, 62],
  ['tsakhia_bankhar_gantulga', 126, 0, 62],
  ['tunnel_vision', 59, 0, 62],
  ['ubiquitous_vig', 208, 4, 46],
  ['urban_art_vernissage', 173, 3, 62],
  ['virtuoso', 181, 0, 62],
  ['wall_to_wall', 67, 3, 46],
  ['warm_reception', 19, 8, 46],
]
type Opening = { id: string; slot: number; shuffle: number; limit: number }
let pool: ReturnType<typeof matchups> | undefined
function probe({ id, slot, shuffle, limit }: Opening) {
  const { side, type } = cards[id]
  const decks = pool ??= matchups('varied')
  const pair: [Deck, Deck] = side === 'runner' ? [decks[0][0], decks[slot][1]] : [decks[slot][0], decks[1][1]]
  const deck = pair[side === 'runner' ? 1 : 0]
  if (!(deck.identity === id || deck.cards[id]) || !canPair(...pair) || pair.some(d => validate(d).length))
    throw Error('Invalid turn-start registration for ' + id)

  const host = ['tranquilizer', 'botulus', 'climactic_showdown'].includes(id)
  const badge = id === 'solidarity_badge', amelia = id === 'amelia_earhart'
  let played = false, prepared = false
  const rows = Array.from(trace(pair, {
    index: shuffle, seed: 'start-' + id, mode: 'policy', limit, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true,
  }, v => {
    const { actions, side: owner, phase } = v
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const run = (server: string) => actions.findIndex(a => a.kind === 'run' && a.server === server)
    let i = -1
    if (phase === 'mulligan')
      return find(owner === side && type !== 'identity' && !v[owner].hand.some(p => p.id === id) ? 'mulligan' : 'keep')
    if (phase === 'action') {
      if (owner === side && !played && type !== 'identity') {
        i = actions.findIndex(a => a.kind === 'play' && a.id === id && (!a.server || a.server === (type === 'ice' ? 'hq' : 'new')))
        if (i >= 0) { played = true; return i }
      }
      if (owner === 'corp') {
        if (!prepared && (host || badge)) {
          i = actions.findIndex(a => a.kind === 'play' && a.id && cards[a.id].type === (host ? 'ice' : 'asset') &&
            a.server === (host ? 'hq' : 'new'))
          if (i >= 0) prepared = true
        }
        // Amelia needs three qualifying multiaccess runs. Install HQ
        // upgrades to give the Runner enough cards to access each time.
        if (amelia) {
          i = actions.findIndex(a => a.kind === 'play' && a.id && cards[a.id].type === 'upgrade' && a.server === 'hq')
          if (i < 0) i = find('draw')
        }
      } else {
        if (id === 'time_bomb' && !played) i = run('archives')
        if (type === 'ice' || id === 'hoshiko_shiro_untold_protagonist' || amelia && played) i = run('hq')
        if (id === 'project_vacheron' || badge && played) i = run('remote1')
        if (id === 'smartware_distributor') i = actions.findIndex(a => a.kind === 'ability' && a.id === id)
      }
      if (i < 0) i = find('credit')
    }
    if (i < 0) i = actions.findIndex(a => a.kind === 'rez' && a.id === id)
    if (i < 0) i = find('continue')
    if (i < 0) i = actions.findIndex(a => a.pickPurpose === 'order' && a.id === id)
    if (i < 0) i = actions.findIndex(a => a.access === (badge ? 'trash' : 'steal') || a.mode === 'decline' || a.answer === false)
    return Math.max(i, 0)
  }))
  if (rows[0].listeners && !rows.some(r => r.type !== 'game' && r.listeners?.includes('fire:turnStart:' + id)))
    throw Error('Did not resolve turn-start listener ' + id)
  return rows
}

export const check = reactionCases(cases.map(([id, slot, shuffle, limit]) => ({ id, slot, shuffle, limit })), probe)
if (import.meta.main) runCases(check)
