/** Manual payment windows. Same shuffled decks for both Runner orders. */
import assert from 'node:assert/strict'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const testing = 'environmental_testing', chip = 'simulchip', drone = 'devadatta_drone'
const twin = 'the_twinning', back = 'the_back', grid = 'shackleton_grid', touch = 'touchstone'
const kit = 'penumbral_toolkit', safe = 'mu_safecracker', gamble = 'sure_gamble'
const criminal = ['afterimage', 'always_have_a_backup_plan', 'backstitching', 'baker', 'blueberry_diesel',
  'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem']

const fixtures = {
  // The fourth install pays out while the entering card still has its own listener.
  testing: {
    index: 0, identity: 'tao_salonga_telepresence_magician',
    cards: [testing, 'pelangi', 'propeller', 'azimat', chip, 'mantle', 'marjanah', 'leech', drone,
      'self_modifying_code', 'creative_commission', gamble, 'daily_casts', 'conduit', 'pinhole_threading'],
    play: [testing, chip, chip, 'credit', 'credit', 'leech', drone],
  },
  // A first Companion install and a later first Companion debit are different turns.
  install: {
    index: 124, identity: 'esa_afontov_eco_insurrectionist',
    cards: ['keiko', 'paladin_poemu', twin, 'fermenter', 'revolver', 'trickster_taka', 'mystic_maemi',
      'leech', 'demolisher', 'banner', 'cookbook', 'botulus', 'cleaver', 'carnivore', gamble],
    play: ['keiko', 'paladin_poemu', 'credit', 'credit', twin, 'fermenter'],
  },
  breaker: {
    index: 3668, identity: 'mercury_chrome_libertador',
    cards: [back, twin, 'marjanah', touch, gamble, ...criminal],
    play: [back, touch, 'credit', 'credit', 'credit', gamble, twin, 'marjanah', 'rd'],
  },
  success: {
    index: 3668, identity: 'mercury_chrome_libertador',
    cards: [back, twin, safe, kit, gamble, ...criminal],
    play: [back, 'credit', 'credit', 'credit', gamble, kit, twin, safe, 'hq'],
  },
}
type Name = keyof typeof fixtures
type Plan = { name: Name; reverse: boolean }

function probe({ name, reverse }: Plan) {
  const { index, cards, identity, play } = fixtures[name]
  const { whitespace, ...rest } = decks.built.cards
  const corp: Deck = { ...decks.built, format: 'open', cards: { ...rest, [grid]: 3, csr_campaign: whitespace } }
  const runner: Deck = { name, identity, format: 'open', side: 'runner',
    cards: Object.fromEntries(cards.map(id => [id, 3])) }
  assert.ok(canPair(corp, runner) && !validate(corp).length && !validate(runner).length)
  const spec = { index, seed: 'credit-listeners', mode: 'policy' as const }
  const todo = [...play], sites = name === 'breaker' ? [grid, 'palisade'] : name === 'success' ? [grid] : []
  const choices: number[] = []
  let paid = false, outside = false, done = false, installed = false
  const path = trace([corp, runner], { ...spec, limit: 130 }, v => {
    const { actions, phase, side, focus, rig } = v
    const find = (kind: string, id?: string) => actions.findIndex(a => a.kind === kind && (!id || a.id === id))
    const trigger = actions[0].trigger
    if (!todo.length && (phase === 'action' && side === 'runner' || name === 'breaker' && phase === 'movement' || phase === 'access')) {
      done = true
      return 0
    }
    if (phase === 'mulligan') return find('keep')
    // Save Poemu's credit for Fermenter so Twinning already sees the payment.
    if (v.funding) return actions.findIndex(a => a.mode === (name === 'install' && todo.length ? 0 : 1))
    if (actions[0].pickPurpose === 'order') {
      if (name === 'testing' && !todo.length) {
        assert.deepEqual(actions.map(a => a.id), [drone, testing])
        installed = true
      }
      if (trigger === 'spendInstalled' || trigger === 'usedHardware') {
        assert.deepEqual(actions.map(a => a.id), name === 'install' ? ['keiko', twin] : [back, twin])
        paid = true
      }
      return reverse ? actions.length - 1 : 0
    }
    if (focus?.id === grid && phase === 'choice') {
      assert.ok(paid)
      for (const id of [back, twin]) assert.equal(rig.find(p => p.id === id)?.counters?.power, 1)
      outside = true
      return actions.findIndex(a => a.answer === false)
    }
    if (phase === 'action' && side === 'corp' && v.corp.clicks) {
      const id = sites.shift()
      return id ? actions.findIndex(a => a.kind === 'play' && a.id === id && a.server === play.at(-1)) : find('credit')
    }
    if (phase === 'action' && side === 'runner' && v.runner.clicks) {
      const id = todo.shift()!
      if (id === 'hq' || id === 'rd') return actions.findIndex(a => a.kind === 'run' && a.server === id)
      return id === 'credit' ? find(id) : find('play', id)
    }
    if (find('rez') >= 0) return find('rez')
    const auto = actions.findIndex(a => a.dynamic === 'auto-pump-and-break')
    if (auto >= 0) return auto
    const answer = actions.findIndex(a => a.answer === (focus?.id === safe))
    if (answer >= 0) return answer
    const decline = actions.findIndex(a => a.mode === 'decline')
    if (decline >= 0) return decline
    return Math.max(0, find('continue'))
  })
  for (const row of path) {
    if (row.type !== 'step') continue
    if (done) break
    choices.push(row.choice)
  }
  assert.ok(done)
  assert.equal(installed, name === 'testing')
  assert.equal(paid, name !== 'testing')
  assert.equal(outside, name === 'breaker' || name === 'success')
  let i = 0
  const rows = Array.from(trace([corp, runner], { ...spec, limit: choices.length, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true }, () => choices[i++]))
  const last = rows.at(-1)
  assert.ok(last?.type === 'end')
  if (name === 'testing') assert.ok(last.state.runner.discard.includes(testing))
  return rows
}

const plans = (Object.keys(fixtures) as Name[]).flatMap(name => [false, true].map(reverse => ({ name, reverse })))
export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)
