// From game/ use node --import ./bench/rust/listener_preload.ts <this file> <listener binary>.
// Live TypeScript deals and prefixes, through return from the interrupted effect.
import assert from 'node:assert/strict'
import { validate } from '../../catalog.ts'
import { trace } from './oracle.ts'
import { reactionCases } from './reaction_check.ts'

const protocol = 'reanimation_protocol'
const barry = 'barry_baz_wong_tri_maf_veteran'
const editorial = 'editorial_division_ad_nihilum'

function pair({ source, ice, harmonic }) {
  return [
    { name: 'Reanimation', identity: editorial, side: 'corp', format: 'open', cards: {
      send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
      [source]: 2, sudden_commandment: 3, ...(harmonic ? { ping: 1, echo: 1 } : { ping: 2 }),
      grubber: 3, [ice]: 3, public_trail: 3, public_access_plaza: 3,
      hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
    } },
    { name: 'On rez', identity: barry, side: 'runner', format: 'open', cards: {
      borrowed_goods: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
      blueberry_diesel: 3, the_twinning: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
      cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
    } },
  ]
}

const plans = []
for (const [source, ice, index, harmonic = false] of [
  [protocol, 'piranhas', 14], [protocol, 'valentao', 21], [protocol, 'bloop', 6],
  ['tucana', 'piranhas', 11], ['tucana', 'valentao', 19], ['tucana', 'bloop', 17],
  [protocol, 'bloop', 599, true],
]) {
  for (const accept of [false, true]) {
    const payable = ice !== 'bloop' || harmonic
    for (const search of accept && payable ? [false, true] : [false])
      plans.push({ source, ice, deal: index, harmonic, accept, search })
  }
}

function run(plan) {
  const { source, ice, deal: index, harmonic, accept, search } = plan
  const tucana = source === 'tucana', payable = ice !== 'bloop' || harmonic
  const deck = pair(plan), spec = { seed: 'split-669', index, limit: 80, mode: 'policy' }
  for (const d of deck) assert.deepEqual(validate(d), [])
  let installs = 0, attacked = false, discarded = false, played = false, stop = false
  let confirmations = 0, searches = 0, derezzes = 0
  const picks = []
  function choose({ actions, side, turn, phase, focus }) {
    const first = actions[0], corp = side === 'corp'
    const pick = predicate => {
      const i = actions.findIndex(predicate)
      assert.ok(i >= 0, 'Missing expected choice at step ' + picks.length)
      return i
    }
    if (phase === 'action' && corp && turn === 1) {
      if (tucana && installs < 2) {
        const [id, server] = [['offworld_office', 'new'], ['tucana', 'remote1']][installs++]
        return pick(x => x.kind === 'play' && x.id === id && x.server === server)
      }
      if (harmonic && !installs) {
        installs++
        return pick(x => x.kind === 'play' && x.id === 'echo' && x.server === 'rd')
      }
      if (harmonic && actions.some(x => x.kind === 'draw')) return pick(x => x.kind === 'draw')
    }
    if (phase === 'action' && !corp && !attacked && (tucana || harmonic)) {
      attacked = true
      return pick(x => x.kind === 'run' && x.server === (tucana ? 'remote1' : 'rd'))
    }
    const rez = actions.findIndex(x => x.kind === 'rez' && x.id === (tucana ? 'tucana' : 'echo'))
    if (rez >= 0) return rez
    if (phase === 'choice') {
      if (first.pickPurpose === 'discard') {
        if (corp && !discarded) {
          discarded = true
          return pick(x => x.id === ice)
        }
        return pick(x => x.id !== protocol)
      }
      if (first.pickPurpose === 'access') return pick(x => x.id !== 'tucana')
      if (first.server) return pick(x => x.server === 'hq')
      if (first.mode === 0) return 0 // Give the entire reduction to rez.
      if (first.answer !== undefined) {
        if (focus?.id === 'tucana') return pick(x => x.answer)
        if (focus?.id === ice) {
          confirmations++
          return pick(x => x.answer === accept)
        }
        if (focus?.id === editorial) {
          searches++
          return pick(x => x.answer === search)
        }
      }
      if (focus?.id === 'bloop' && first.id === 'echo') {
        derezzes++
        return pick(x => x.id === 'echo')
      }
      if (corp && (tucana || first.pickPurpose === 'install') && actions.some(x => x.id === ice))
        return pick(x => x.id === ice)
      return pick(x => x.mode === 'decline')
    }
    if (tucana && phase === 'access') return pick(x => x.access === 'leave' || x.access === 'steal')
    if (!tucana && corp && phase === 'action' && turn === 2 && !played) {
      played = true
      return pick(x => x.id === protocol)
    }
    if (tucana ? attacked && phase === 'response' : played && corp && phase === 'action') stop = true
    for (const kind of ['keep', 'continue', 'credit', 'pass', 'end-turn']) {
      const i = actions.findIndex(x => x.kind === kind)
      if (i >= 0) return i
    }
    return 0
  }
  for (const row of trace(deck, spec, view => {
    const i = choose(view)
    picks.push(i)
    return i
  })) {
    if (!stop) continue
    assert.equal(row.state.corp.badPub, Number(accept && payable))
    break
  }
  assert.ok(stop)
  assert.equal(confirmations, 1)
  assert.equal(searches, Number(accept && payable))
  assert.equal(derezzes, Number(accept && harmonic))
  let i = 0
  return Array.from(trace(deck, { ...spec, limit: picks.length, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, accessLinks: true, currentLinks: true }, () => picks[i++]))
}

const verify = process.argv[2]
assert.ok(verify, 'Supply a listener-audit executable as the first argument')
console.log(reactionCases(plans, run)({ verify, listeners: true, quiet: true }))
