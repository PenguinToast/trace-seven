/** Replace a card during success, play through its install prompts and stop
 * at the first R&D access. Run with --verify EXE and optionally --listeners.
 */
import { cards, decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const tree = 'world_tree', reality = 'nbn_reality_plus', valentina = 'valentina_ferreira_carvalho'
const replacements = [
  // On the actual varied registration, the memory choice can trash World
  // Tree itself before the incoming program offers to host a grip card.
  { install: 'read_write_share', trash: 'coalescence', seedIndex: 15, limit: 76 },
  { install: 'boomerang', trash: 'simulchip', seedIndex: 23, limit: 71 },
  { install: 'borrowed_goods', trash: 'simulchip', seedIndex: 17, limit: 72 },
  { install: valentina, trash: 'telework_contract', seedIndex: 35, limit: 72 },
]
const plans = replacements.flatMap(plan => [false, true].map(second => ({ ...plan, second })))
let varied: ReturnType<typeof matchups> | undefined
function pair(install: string): [Deck, Deck] {
  const pool = varied ??= matchups('varied')
  if (install === 'read_write_share') return pool[178]
  const corp = install === 'borrowed_goods' ? pool.find(([d]) => d.identity === reality)![0]
    : { ...decks.built, format: 'open' }
  const runner: Deck = {
    name: 'World Tree', format: 'open', side: 'runner', identity: 'dewi_subrotoputri_pedagogical_dhalang',
    cards: Object.fromEntries([tree, 'simulchip', 'boomerang', 'borrowed_goods', valentina,
      'telework_contract', 'propeller', 'coalescence', 'read_write_share', 'conduit', 'cordyceps',
      'creative_commission', 'sure_gamble', 'azimat', 'nanuq'].map(id => [id, 3])),
  }
  return [corp, runner]
}

function probe({ install, trash, seedIndex, limit, second }: typeof plans[number]) {
  const lists = pair(install)
  if (lists.some(d => validate(d).length) || !canPair(...lists)) throw Error('Invalid replacement registration')
  let ice = 0
  const rows = Array.from(trace(lists, {
    seed: 'world-tree-e270', index: seedIndex, limit, mode: 'policy', tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, accessLinks: true, currentLinks: true,
  }, ({ actions, phase, side, rig, focus }) => {
    const find = (kind: string, id?: string, server?: string) => actions.findIndex(
      a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (side === 'corp' && find('score') >= 0) return find('score')
    if (phase === 'action') {
      let i = -1
      if (side === 'runner') {
        const next = [tree, trash].find(id => !rig.some(p => p.id === id))
        i = next ? find('play', next) : find('run', undefined, 'rd')
      } else if (install === valentina) {
        // Score three points before the Runner's second turn.
        i = find('advance')
        if (i < 0) i = find('play', 'send_a_message', 'new')
      } else if (install === 'boomerang' && ice < 2) {
        i = actions.findIndex(a => a.kind === 'play' && a.server === 'hq' && a.id && cards[a.id].type === 'ice')
        if (i >= 0) ice++
      }
      return i < 0 ? find('credit') : i
    }
    // Resolve the identity before or after the suspended installation.
    if (actions[0].trigger === 'success') return second ? actions.findIndex(a => a.id === tree) : 0
    if (focus?.id === tree) return find('select', actions[0].pickPurpose === 'trash' ? trash : install)
    if (phase === 'choice') {
      if (focus?.id === install || focus?.id === reality)
        return second ? actions.length - 1 : 0
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      return 0
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    return find('continue')
  }))
  const last = rows.at(-2), choice = rows.at(-3)
  const print = (piece?: object | null) => piece && 'id' in piece && piece.id
  if (last?.type !== 'step' || last.phase !== 'access' || !last.view.rig.some(p => print(p) === install)
      || choice?.type !== 'step' || choice.view.run?.phase !== 'success'
      || print(choice.view.focus) !== (install === 'borrowed_goods' ? reality : install))
    throw Error('Missing install interruption or access after ' + install)
  return rows
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
