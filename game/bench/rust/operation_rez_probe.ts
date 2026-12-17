/**
 * Reanimation Protocol resolving through Corp and Runner rez triggers.
 * node --experimental-strip-types bench/rust/operation_rez_probe.ts [--case N] [--verify EXE]
 */
import assert from 'node:assert/strict'
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const protocol = 'reanimation_protocol', prototype = 'working_prototype', barry = 'barry_baz_wong_tri_maf_veteran'
const editorial = 'editorial_division_ad_nihilum'
const pair: [Deck, Deck] = [
  { name: 'Reanimation', identity: editorial, side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    [protocol]: 2, [prototype]: 2, stavka: 2, hansei_review: 1,
    grubber: 3, piranhas: 3, public_trail: 3, public_access_plaza: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'On rez', identity: barry, side: 'runner', format: 'open', cards: {
    borrowed_goods: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, the_twinning: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]


type Plan = {
  ice: 'palisade' | 'stavka' | 'grubber'
  order: number[] // indices in successive Corp menus after playing the operation
  trash?: 1 | 2
  install?: boolean
  search?: boolean
  remote?: boolean
  unaffordable?: boolean
}

export const plans: Plan[] = [
  { ice: 'palisade', order: [0] },
  { ice: 'palisade', order: [1], install: true, search: true },
  // Trashing a pending Prototype removes its listener. A resolved copy is also a valid target.
  { ice: 'stavka', order: [0], trash: 1, install: true },
  { ice: 'stavka', order: [0, 1], search: true },
  { ice: 'stavka', order: [1, 0], trash: 1 },
  { ice: 'stavka', order: [2, 0], trash: 1, install: true, search: true },
  { ice: 'stavka', order: [1, 1], trash: 2, search: true },
  // Grubber on a central interrupts the Corp group with Editorial. A remote gives no bad publicity.
  { ice: 'grubber', order: [0, 1], install: true, search: true },
  { ice: 'grubber', order: [1, 0] },
  { ice: 'grubber', order: [2, 1], search: true },
  { ice: 'grubber', order: [2, 0], remote: true, install: true },
  { ice: 'stavka', order: [], unaffordable: true },
]

export function probe(plan: Plan) {
  assert(canPair(...pair) && pair.every(d => !validate(d).length))
  const spec = { seed: 'operation-rez', index: 345, limit: 80, mode: 'policy' as const }
  const { ice, order } = plan, server = plan.remote ? 'remote1' : 'hq'
  const rezzed = !plan.unaffordable, liability = ice === 'grubber'
  const picks: number[] = []
  let played = 0, discarded = 0, ordered = 0, sawBarry = false, sawEditorial = false, sawStavka = false
  const game = trace(pair, spec, ({ actions, phase, side, focus, corp, rig, servers }) => {
    const find = (kind: string, id?: string, destination?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || id === a.id) && (!destination || a.server === destination))
    const decline = () => actions.findIndex(a => a.mode === 'decline')
    const first = actions[0]
    let i = -1
    if (phase === 'choice') {
      if (first.pickPurpose === 'discard') i = find('select', discarded++ ? 'regolith_mining_license' : ice)
      else if (first.pickPurpose === 'order') {
        assert.equal(first.trigger, 'rez')
        if (played < 5) i = 0 // The second Prototype has just been rezzed.
        else {
          assert(!sawBarry)
          if (!ordered) assert.deepEqual(actions.map(a => a.id),
            ice === 'palisade' ? [prototype, prototype] : [ice, prototype, prototype])
          i = order[ordered++]
        }
      } else if (focus?.id === barry) {
        assert(!sawBarry && ordered === order.length)
        assert.equal(corp.badPub, Number(liability && !plan.remote))
        sawBarry = true
        i = plan.install ? find('select', 'the_twinning') : decline()
      } else if (focus?.id === editorial) {
        assert.equal(sawBarry, !liability)
        if (first.answer !== undefined) {
          assert(!sawEditorial)
          sawEditorial = true
          i = actions.findIndex(a => a.answer === !!plan.search)
        } else i = find('select', 'public_trail')
      } else if (focus?.id === 'stavka' && first.pickPurpose === 'trash') {
        assert(!sawStavka && !sawBarry)
        sawStavka = true
        i = plan.trash ? plan.trash - 1 : decline()
      } else if (first.server) i = actions.findIndex(a => a.server === server)
      else if (first.kind === 'select' && first.pickPurpose === 'install') i = find('select', ice)
      else i = actions.findIndex(a => a.mode === (plan.unaffordable ? 10 : 0))
    } else if (find('rez', prototype) >= 0) i = find('rez', prototype)
    else if (phase === 'action' && side === 'corp' && corp.clicks) {
      const step = played++
      if (step === 0 || step === 3) i = find('play', prototype, 'new')
      else if (step < 3) i = find('draw')
      else if (step === 4) i = find('play', protocol)
      else {
        assert.equal(corp.clicks, 1)
        assert(corp.discard.some(p => p.id === protocol))
        assert.equal(sawStavka, rezzed && ice === 'stavka')
        assert.equal(sawBarry, rezzed)
        assert.equal(sawEditorial, rezzed && !plan.remote)
        assert.equal(corp.badPub, Number(sawEditorial))
        assert.equal(corp.hand.some(p => p.id === 'public_trail'), !!plan.search)
        assert.equal(rig.some(p => p.id === 'the_twinning'), !!plan.install)
        const installed = servers.find(s => s.id === server)?.ice[0]
        assert.equal(installed?.id, ice)
        assert.equal(!!installed?.rezzed, rezzed)
        for (const n of [1, 2]) {
          const root = servers.find(s => s.id === 'remote' + n)?.root[0]
          assert.equal(root?.counters?.power, n === plan.trash ? undefined : 3 - n + Number(rezzed))
        }
        i = find('credit')
      }
    } else for (const k of ['keep', 'continue', 'credit', 'pass', 'end-turn']) if ((i = find(k)) >= 0) break
    assert(actions[i], 'Unexpected prompt at step ' + picks.length)
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (played !== 6 || row.type !== 'step' || row.phase !== 'response') continue
    assert.equal(row.state.corp.credits, 2)
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No response after the post-Reanimation credit action')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
