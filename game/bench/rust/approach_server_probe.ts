/**
 * Open registrations for post-priority server tolls and the first-approach
 * psi game. Keep the response to the run so dangling siblings are observable.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/approach_server_probe.ts --listeners [--case N] [--verify EXE]
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const psi = 'letheia_nisei', voidCard = 'anoetic_void', toll = 'manegarm_skunkworks'
const grid = 'cayambe_grid', nano = 'nanisivik_grid', clock = 'overclock'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const corp: Deck = {
  name: 'Root', identity: 'au_co_the_gold_standard_in_clones', side: 'corp', format: 'open',
  cards: { ...triples('send_a_message', 'offworld_office', 'orbital_superiority', 'hedge_fund', psi,
    voidCard, nano, 'palisade', 'tithe', 'csr_campaign', 'petty_cash', 'regolith_mining_license', 'whitespace'),
    [toll]: 2, [grid]: 1, akhet: 1, vaporframe_fabricator: 1, byte: 1 },
}
const runner: Deck = {
  name: 'Approach', identity: 'tao_salonga_telepresence_magician', side: 'runner', format: 'open',
  cards: triples('euler', 'gamedragon_pro', 's_dobrado', clock, 'aircheck', 'aniccam', 'azimat',
    'basilar_synthgland_2kvj', 'beatriz_friere_gonzalez', 'beta_build', 'burner', 'cataloguer',
    'chromatophores', 'coalescence', 'conduit'),
}

const repeat = { deal: 6, plays: [psi, toll, 'palisade'] }
const empty = { deal: 159, plays: [nano, voidCard, toll] }
// Only Letheia remembers an earlier approach. Below, the grid and
// Anoetic also order with Manegarm when neither can currently act.
const plans = [
  { name: 'return', ...repeat }, { name: 'jack', ...repeat }, { name: 'pay', ...repeat },
  { name: 'no targets', ...empty }, { name: 'end first', ...empty },
  { name: 'reveal', deal: 3, plays: [nano, 'draw', 'draw'] },
  { name: 'split', deal: 197, plays: [grid, 'akhet', 'advance'] },
  { name: 'receipt', deal: 982, plays: [voidCard] },
  { name: 'receipt first', deal: 57, plays: [voidCard, toll] },
  { name: 'shift', deal: 113, plays: [psi, voidCard, toll] },
]

function probe({ name, deal: index, plays }: typeof plans[number]) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid server registrations')
  const spec = { seed: 'server', index, mode: 'policy' as const, limit: 90 }
  const picks: number[] = []
  let c = 0, ran = false, tolls = 0
  const game = trace([corp, runner], spec, ({ actions, phase, side, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const choose = (id: string) => actions.findIndex(a => a.id === id)
    const yes = (x: boolean) => actions.findIndex(a => a.answer === x)
    const purpose = actions[0].pickPurpose
    let i = 0
    if (actions.length === 1) i = 0
    else if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action') {
      if (side === 'runner') {
        ran = true
        i = name === 'split' ? choose(clock) : actions.findIndex(a => a.kind === 'run' && a.server === 'archives')
      } else {
        const next = plays[c++] ?? 'credit'
        i = ['draw', 'credit', 'advance'].includes(next) ? find(next) :
          actions.findIndex(a => a.kind === 'play' && a.id === next && a.server === 'archives')
      }
    } else if (phase === 'choice') {
      if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
      else if (purpose === 'order' && actions[0].trigger === 'trash') i = Number(name === 'receipt first')
      else if (purpose === 'order') i = name === 'end first' || name === 'pay' ? choose(toll) : 0
      else if (purpose === 'psiBid') i = actions.findIndex(a => a.mode === (side === 'runner' && name !== 'pay' ? 1 : 0))
      else if (purpose === 'run') i = actions.findIndex(a => a.mode === 'archives')
      else if (purpose === 'jackOut') i = yes(name === 'jack')
      else if (purpose === 'discard') i = Math.max(0, choose('whitespace'))
      else if (purpose === 'trash') i = choose('vaporframe_fabricator') >= 0
        ? choose('vaporframe_fabricator') : choose(name === 'receipt' ? 'byte' : 'palisade')
      else if (focus?.id === clock) i = actions.findIndex(a => a.mode === 1)
      else if (focus?.id === voidCard) i = yes(name.startsWith('receipt'))
      else if (focus?.id === toll) {
        const mode = name === 'pay' ? 'pay' : name === 'return' && tolls === 0 ? 'click' : 'end'
        tolls++
        i = actions.findIndex(a => a.mode === mode)
      } else if (focus?.id === psi || focus?.id === grid) i = yes(true)
      else if (focus?.id === nano) i = choose('whitespace')
      else i = 0
    } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    else {
      const rez = actions.findIndex(a => a.kind === 'rez' && a.id && [grid, nano, toll, voidCard, psi].includes(a.id))
      i = rez >= 0 ? rez : find('continue')
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!ran || row.type !== 'step' || row.phase !== 'response') continue
    let i = 0
    return Array.from(trace([corp, runner], { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No response to run in ' + name)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
