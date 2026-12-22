/** Isolated TS evidence for a prospective native turn-start family.
 * Run income_scope.py from the operator game/ directory. Never consumed by PPO.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import type { Deck } from '../../../catalog.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, ext, registry, lists } = engine
const pad = 'pad_campaign'
const keys = (x: object) => Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort().join()
const roots = ext.ids.filter(id => {
  const c = catalog.cards[id]
  return c.side === 'corp' && (c.type === 'asset' || c.type === 'upgrade') && registry[id].on?.turnStart
})
// Scope by actual atStart condition and definition shape. Neither the
// printed sentence nor an AI hint establishes what the callback does.
const own = registry[pad].when!.turnStart
assert.equal(typeof own, 'function')
const simple = roots.filter(id => {
  const d = registry[id]
  return d.when?.turnStart === own && keys(d.when) === 'turnStart' && keys(d.on!) === 'turnStart' &&
    ['on,when', 'ai,on,when', 'ai,on,orderText,rez,when'].includes(keys(d))
})

// Exhaust the matching definitions on this revision. Other hooks already
// rule out Marilyn (trash), Mental Health Clinic (modifier), Server
// Diagnostics (install), and Reboot Engagement Metrics (delayed tag).
const excluded = {
  extraEffect: ['public_health_portal', 'otto_campaign'],
  conditional: ['commercial_bankers_group', 'reboot_commercial_bankers_group', 'expo_grid', 'reboot_expo_grid',
    'reboot_nootropics_campaign', 'reboot_cdo_portfolio'],
  optionalIncome: ['api_s_keeper_isobel', 'personalized_portal', 'rashida_jaheem', 'reboot_recycling_plant'],
  other: ['warm_reception', 'clone_suffrage_movement', 'clyde_van_rite', 'constellation_protocol',
    'reboot_constellation_protocol', 'early_premiere', 'reboot_early_premiere', 'museum_of_history',
    'palana_agroplex', 'sensie_actors_union', 'tech_startup'],
}
type Case = { id: string, seed: number, load: number, payout: number, last?: 'draw' | 'clicks' }
const cases: Case[] = [
  { id: 'adonis_campaign', seed: 5, load: 12, payout: 3 },
  { id: 'eve_campaign', seed: 13, load: 16, payout: 2 },
  { id: 'launch_campaign', seed: 13, load: 6, payout: 2 },
  { id: 'reboot_eve_campaign', seed: 27, load: 16, payout: 2 },
  { id: 'refuge_campaign', seed: 4, load: 0, payout: 2 },
  // Existing campaigns are near-misses. Nico also uses ownerTurn instead of own.
  { id: 'nico_campaign', seed: 13, load: 9, payout: 3, last: 'draw' },
  { id: 'otto_campaign', seed: 13, load: 6, payout: 2, last: 'clicks' },
]
const family = [pad, ...cases.filter(t => !t.last).map(t => t.id)]
assert.deepEqual(simple, [...family, ...Object.values(excluded).flat()].sort((a, b) => ext.map.index(a) - ext.map.index(b)))
assert.equal(roots.length, 94)
assert.equal(registry.reboot_eve_campaign.rez, registry.eve_campaign.rez)
assert.equal(registry.reboot_eve_campaign.on?.turnStart, registry.eve_campaign.on?.turnStart)
const inventory = [pad, ...cases.map(t => t.id)].map(id => {
  const c = catalog.cards[id], n = ext.map.index(id), d = registry[id]
  assert.equal(c.type, 'asset')
  const { load, payout, last } = cases.find(t => t.id === id) ?? { load: 0, payout: 1 }
  assert.equal(typeof d.rez, load ? 'function' : 'undefined')
  const edition = catalog.historicalIds.has(id) ? 'historical' : catalog.rebootIds.has(id) ? 'reboot' : 'prefix'
  assert.equal(edition === 'prefix', n <= 613)
  return { id, n, edition, cost: c.cost, load, payout, last, family: family.includes(id) }
})

const income = inventory.filter(t => t.family && t.edition !== 'prefix')
  .map(({ id, n: index, load, payout }) => ({ id, index, card: printData(catalog.cards[id]), load, payout }))
  .sort((a, b) => a.index - b.index)
assert.deepEqual(income.map(t => t.index), [631, 1027, 1316, 1531, 1834])

// The three SHA-pinned catalog-probe manifests in catalog_replay.py, in
// breaker, vanilla and Reboot order. E1170 pins the index-to-print map.
const admitted = new Set([
  701, 867, 1078, 1104, 1119, 1325, 1411, 1426, 1494, 1555, 1679, 1861, 1875, 1881, 1969, 2006, 2034,
  2063, 2223, 2271, 2542, 2644,
  717, 719, 887, 1019, 1202, 1623, 1633, 1774, 1914, 2099, 2121, 2211, 2324, 2351, 2429, 2459, 2516,
  2589, 2590, 2608,
  622, 642, 722, 944, 1366, 1622, 1692, 1778, 1813, 2094, 2304,
  ...income.map(t => t.index),
])
assert.equal(admitted.size, 58)

// One validated registration per target, in its own format. No state edits
// or forced draws. The two trigger orders use exactly the same opening.
function pair(id: string): [Deck, Deck] {
  if (id === 'reboot_eve_campaign') {
    // Same pair as catalog_reboot.ts, substituting the two campaigns
    // for three copies each of Beanstalk Royalties and Restructure.
    const format = lists.library['reboot-precon-15'].format
    assert.equal(format, 'history:reboot-new_normal:')
    const copies = (n: number, ...ids: string[]) => Object.fromEntries(ids.map(id => [id, n]))
    const corp: Deck = {
      name: 'Reboot defense', identity: 'reboot_custom_biotics_engineered_for_success', side: 'corp', format,
      cards: copies(3, 'false_lead', 'hedge_fund', 'bastion', 'enigma', 'quandary', 'spiderweb',
        'vanity_project', 'wall_of_static', 'reboot_rototurret', 'reboot_hourglass', 'reboot_rainbow',
        'mandatory_upgrades', 'reboot_biotic_labor', pad, id),
    }
    const runner: Deck = {
      name: 'Reboot rig', identity: 'reboot_the_professor_keeper_of_knowledge', side: 'runner', format,
      cards: {
        ...copies(3, 'daily_casts', 'self_modifying_code', 'sure_gamble', 'reboot_torch', 'access_to_globalsec',
          'akamatsu_mem_chip', 'diesel', 'quality_time', 'reboot_cybersolutions_mem_chip', 'reboot_dyson_mem_chip',
          'reboot_public_sympathy'),
        mimic: 2,
        ...copies(1, 'corroder', 'reboot_yog_0', 'reboot_aurora', 'reboot_ninja', 'reboot_morning_star',
          'reboot_peacock', 'reboot_force_of_nature', 'reboot_leviathan', 'reboot_garrote', 'reboot_gingerbread'),
      },
    }
    return [corp, runner]
  }
  const a = lists.library['spar-hb'], b = lists.library['spar-anarch']
  const corp: Deck = { ...a, format: 'unlimited', cards: { ...a.cards, seamless_launch: 3, [pad]: 3, [id]: 3 } }
  for (const k of ['n_pot', 'spin_doctor', 'predictive_planogram', 'hansei_review', 'nico_campaign'])
    if (k !== id) delete corp.cards[k]
  const runner: Deck = { ...b, format: 'unlimited', cards: { ...b.cards, leech: 3 } }
  delete runner.cards.mutual_favor
  return [corp, runner]
}

function fixture({ id, load, payout, last }: Case, first: number): Check {
  const ids = [id, pad], uids: string[] = []
  let count = 0, single = 0
  return {
    choose(v) {
      const m = v.actions
      if (m[0].pickPurpose === 'order') return first
      const target = ids[uids.length]
      const install = target && (uids.length || v.corp.credits >= 8) &&
        m.find(a => a.kind === 'play' && a.id === target && a.server === 'new')
      const draw = v.side === 'corp' && count >= 3
      return m.indexOf(install || m.find(a => a.kind === 'rez' && a.id === target) ||
        m.find(a => a.kind === (draw ? 'draw' : 'credit')) || m.find(a => a.kind === 'continue') || m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (uids.length === 2 && v.active === 'runner' && g.active === 'runner')
        assert.equal(g.corp.credits, v.corp.credits)
      if (a.kind === 'rez') {
        assert.equal(a.id, ids[uids.length])
        const p = g.servers.flatMap(s => s.root).find(p => p.uid === a.card)
        assert.ok(p?.rezzed)
        assert.equal(g.corp.credits, v.corp.credits - Number(catalog.cards[p.id].cost))
        assert.equal(p.counters.credit ?? 0, uids.length ? 0 : load)
        uids.push(p.uid)
      } else if (a.pickPurpose === 'order') {
        assert.equal(v.side, 'corp')
        assert.equal(v.active, 'corp')
        assert.equal(selected, first)
        assert.deepEqual(v.actions.map(x => [x.id, x.card, x.trigger, x.pickPurpose]),
          ids.map((k, i) => [k, uids[i], 'turnStart', 'order']))
        count++
        const empty = load > 0 && count * payout === load
        const root = g.servers.flatMap(s => s.root)
        const p = root.find(p => p.uid === uids[0])
        assert.ok(root.some(p => p.uid === uids[1] && p.rezzed))
        assert.equal(g.corp.credits, v.corp.credits + payout + 1)
        assert.equal(g.corp.clicks, 3 + (empty && last === 'clicks' ? 2 : 0))
        // The last mandatory draw can exhaust R&D while Refuge is still in play.
        const draws = empty && last === 'draw' ? 2 : 1
        assert.equal(g.corp.hand.length, v.corp.hand.length + Math.min(v.corp.deck, draws), id + ' turn ' + v.turn)
        if (empty) {
          assert.ok(!p && g.corp.discard.some(t => t.uid === uids[0]))
        } else {
          assert.ok(p?.rezzed)
          assert.equal(p.counters.credit ?? 0, load ? load - count * payout : 0)
        }
      } else if (load && count * payout === load && v.phase === 'start-window' &&
          v.active === 'corp' && g.corp.credits !== v.corp.credits) {
        assert.equal(g.corp.credits, v.corp.credits + 1)
        single++
      }
    },
    finish(g) {
      assert.equal(g.winner, 'runner')
      assert.equal(uids.length, 2)
      if (load) {
        assert.equal(count * payout, load)
        assert.ok(single > 0)
      } else assert.ok(count >= 3)
    },
  }
}

const trials = cases.flatMap(t => [0, 1].map(first => ({ t, first })))
const pairs = trials.map(({ t }) => pair(t.id))
const registered = new Set<number>()
for (const decks of pairs) for (const deck of decks) {
  assert.deepEqual(catalog.validate(deck), [])
  for (const id of [deck.identity, ...Object.keys(deck.cards)]) {
    const n = ext.map.index(id)
    assert.ok(n <= 613 || admitted.has(n), 'Outside catalog-probe: ' + id)
    registered.add(n)
  }
}
assert.ok(income.every(t => registered.has(t.index)))

if (mode === '--catalog') console.log(JSON.stringify({ income }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
// Ordinary rollouts supply every choice. Never run fixture checks on them.
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else {
  assert.ok(!mode || mode === '--tapes')
  const tapes = await replay(engine, pairs, {
    seeds: trials.map(({ t }) => 'new-income/' + t.seed),
    start: i => fixture(trials[i].t, trials[i].first),
  })
  const { checked } = tapes
  console.log(JSON.stringify(mode === '--tapes' ? tapes : {
    roots: roots.length, simple: simple.length, excluded, inventory,
    registered: registered.size, priorSupplemental: [...registered].filter(n => n > 613).length - income.length,
    games: checked.length, frames: checked.reduce((n, r) => n + r.steps - r.passes, 0),
    forced: checked.reduce((n, r) => n + r.passes, 0),
    digest: createHash('sha256').update(JSON.stringify(checked)).digest('hex'),
  }))
}
