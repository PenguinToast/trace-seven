/**
 * Legal manual openings. Distinguish access replacements, access-triggered
 * effects, and the separate rewards for trashing the accessed card.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/access_probe107.ts --listeners [--verify EXE]
 */
import assert from 'node:assert/strict'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const csr = 'csr_campaign', hub = 'superconducting_hub', act = 'the_class_act'
const audrey = 'audrey_v2', heli = 'heliamphora', charm = 'charm_offensive', nurse = 'nurse_hanh'
const mary = 'pretty_mary_da_silva', drone = 'devadatta_drone', cash = 'sure_gamble'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const corp: Deck = {
  name: 'Access', format: 'open', side: 'corp', identity: 'bangun_when_disaster_strikes',
  cards: { ...triples('send_a_message', 'offworld_office', hub, 'b_1001', csr, 'flyswatter', 'hedge_fund',
    'lamplighter', 'mahkota_langit_grid', 'palisade', 'regolith_mining_license', 'tithe', 'whitespace',
    'tranquility_home_grid'), orbital_superiority: 1, perfect_recall: 2 },
}
const runner: Deck = {
  name: 'Observe', format: 'open', side: 'runner', identity: 'rene_loup_arcemont_party_animal',
  cards: { ...triples(audrey, heli, charm, nurse, mary, drone, cash, 'abaasy', 'amanuensis', 'arruaceiras_crew',
    'banner', 'begemot', 'bling', 'boi_tata'), the_class_act: 1, botulus: 2 },
}
const plans = [
  // The same agenda installed face-up and facedown.
  { deal: 2, installed: hub, plays: ['remote1'] },
  { deal: 2, installed: hub, plays: ['remote1'], decline: true },
  // Both orders of Loup and Audrey, including a draw interrupt.
  { deal: 1838, installed: csr, plays: [cash, act, audrey, 'remote1'] },
  { deal: 1838, installed: csr, plays: [cash, act, audrey, 'remote1'], reverse: true },
  // The Drone must spend before Mary sees a multiaccess.
  { deal: 11, plays: [drone, mary, 'rd'] },
  { deal: 11, plays: [drone, mary, 'rd'], decline: true },
  // Two newly flipped cards. Rezzed CSR matches its title only. An
  // unrezzed Palisade can match the ice Tithe despite a different title.
  { deal: 347, installed: csr, plays: [act, nurse, charm] },
  { deal: 347, installed: 'palisade', plays: [act, nurse, charm], hidden: true },
  { deal: 16101, installed: csr, plays: [nurse, heli, heli, charm], decline: true },
  { deal: 16101, installed: csr, plays: [nurse, heli, heli, charm], reverse: true },
]

function probe({ deal, installed, plays, reverse, decline, hidden }: typeof plans[number]) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid access registrations')
  const c = installed ? [installed] : []
  if (plays.includes(charm)) c.push('draw', 'draw')
  const r = [...plays]
  const rows = Array.from(trace([corp, runner], {
    seed: 'access107', index: deal, mode: 'policy', limit: 54, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ phase, side, actions, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const next = (side === 'corp' ? c : r).shift() ?? 'credit'
      if (next === 'credit' || next === 'draw') return find(next)
      if (next === 'remote1' || next === 'rd') return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === (hidden ? 'hq' : 'new')))
    }
    if (phase === 'access') return actions.findIndex(a => a.access === (installed === csr ? 'trash' : 'leave'))
    if (phase === 'choice') {
      if (focus?.id === drone) return actions.findIndex(a => a.mode === 1)
      if (actions[0].trigger) return reverse ? actions.length - 1 : 0
      if (actions[0].pickPurpose === 'discard') {
        const ice = actions.findIndex(a => a.id === 'tithe')
        if (hidden && ice >= 0) return ice
        return Math.max(0, actions.findIndex(a => a.id === csr))
      }
      if (actions[0].pickPurpose === 'replace') return actions.findIndex(a => a.mode === 'decline')
      if (actions[0].answer !== undefined) return Number(!!decline)
      return 0
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id === csr)
    return plays.includes(charm) && !hidden && rez >= 0 ? rez : find('continue')
  }))
  const accesses = rows.filter(r => r.type === 'step' && r.phase === 'access').length
  const hosting = plays.includes(heli) && !decline
  assert.equal(accesses, plays.includes(mary) ? (decline ? 2 : 3) : plays.includes(charm) ? (hosting ? 0 : 2) : 1)
  if (rows[0].type === 'game' && rows[0].listeners) {
    const fired = rows.flatMap(row => row.type === 'game' ? [] : row.listeners ?? [])
      .filter(key => /^fire:(access|accessCount|accessTrash|archivesFlipped|beforeArchivesAccess|beforeDraw):/.test(key))
      .map(key => key.split(':')[2])
    if (installed === hub) assert.deepEqual(fired, decline ? [] : [corp.identity])
    else if (plays.includes(audrey)) assert.deepEqual(fired, reverse ? [audrey, runner.identity, act] : [runner.identity, act, audrey])
    else if (plays.includes(mary)) assert.deepEqual(fired, [mary])
    else if (!plays.includes(heli)) {
      assert.deepEqual(fired, [nurse, act, charm])
      const marked = rows.flatMap(row => row.type === 'step' && row.listeners?.includes('fire:access:' + charm)
        ? [row.view.accessing?.id] : [])
      assert.deepEqual(marked, [hidden ? 'tithe' : csr])
    }
    else assert.deepEqual(fired, hosting ? [nurse, heli, heli, heli] : [nurse, heli, heli, charm, heli, heli])
  }
  return rows
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
