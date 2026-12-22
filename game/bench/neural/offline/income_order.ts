/** Resolve income conditions when a turn-start instruction fires.
 * Use the 3dff21768 game archive staged by catalog_revision.stage().
 * Only --tapes and the standalone diagnostic use scripted decisions.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import type { Deck } from '../../../catalog.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, lists, ext } = engine
const expo = 'expo_grid', bankers = 'commercial_bankers_group', pad = 'pad_campaign'
const trials = [
  { id: expo, partner: 'launch_campaign', seed: 26, load: 6 },
  { id: bankers, partner: pad, seed: 0, load: 0 },
  { id: 'reboot_' + expo, partner: 'reboot_eve_campaign', seed: 15, load: 16 },
  { id: 'reboot_' + bankers, partner: pad, seed: 10, load: 0 },
]
type Trial = typeof trials[number]

// The shared own-turn predicate still matches when the eventual payout
// is zero. The two Reboot prints retain the original behavior.
const own = registry[pad].when!.turnStart
assert.equal(typeof own, 'function')
const keys = (x: object) => Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort().join()
const conditional = trials.map(({ id }) => {
  const c = catalog.cards[id], d = registry[id], grid = id.endsWith(expo)
  assert.equal(c.side, 'corp')
  assert.equal(c.type, grid ? 'upgrade' : 'asset')
  assert.equal(keys(d), 'on,when')
  assert.equal(keys(d.when!), 'turnStart')
  assert.equal(d.when!.turnStart, own)
  assert.equal(keys(d.on!), 'turnStart')
  assert.equal(typeof d.on!.turnStart, 'function')
  assert.equal(d.on!.turnStart, registry[grid ? expo : bankers].on!.turnStart)
  return { id, index: ext.map.index(id), card: printData(c),
    condition: grid ? 'rezzed_asset' : 'unprotected', payout: grid ? 1 : 3 }
}).sort((a, b) => a.index - b.index)
assert.deepEqual(conditional.map(x => x.index), [848, 1043, 1756, 1843])

// Substitute the pair under test in the E1325 registrations.
function pair({ id, partner }: Trial): [Deck, Deck] {
  if (id.startsWith('reboot_')) {
    const format = lists.library['reboot-precon-15'].format
    const copies = (n: number, ...ids: string[]) => Object.fromEntries(ids.map(id => [id, n]))
    const corp: Deck = {
      name: 'Reboot defense', identity: 'reboot_custom_biotics_engineered_for_success', side: 'corp', format,
      cards: copies(3, 'false_lead', 'hedge_fund', 'bastion', 'enigma', 'quandary', 'spiderweb',
        'vanity_project', 'wall_of_static', 'reboot_rototurret', 'reboot_hourglass', 'reboot_rainbow',
        'mandatory_upgrades', 'reboot_biotic_labor', partner, id),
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
  const corp: Deck = { ...a, format: 'unlimited', cards: { ...a.cards, seamless_launch: 3, [partner]: 3, [id]: 3 } }
  for (const k of ['n_pot', 'spin_doctor', 'predictive_planogram', 'hansei_review', 'nico_campaign']) delete corp.cards[k]
  const runner: Deck = { ...b, format: 'unlimited', cards: { ...b.cards, leech: 3 } }
  delete runner.cards.mutual_favor
  return [corp, runner]
}

// Install the partner first. Expiring it removes the piece ahead of
// Expo in the same root. PAD and Bankers instead use distinct remotes.
function fixture({ id, partner, load }: Trial, conditionalFirst: boolean): Check {
  const grid = load > 0
  let target = '', asset = '', site = '', ice = ''
  let exposed = false, funded = false, orders = 0, post = 0
  return {
    choose(v) {
      const m = v.actions
      if (m[0].pickPurpose === 'replace') {
        const keep = m.findIndex(a => a.kind === 'choice' && !a.card)
        assert.ok(grid && asset && !target && keep >= 0)
        return keep
      }
      if (m[0].pickPurpose === 'order') {
        const first = conditionalFirst ? target : asset
        const selected = m.findIndex(a => a.card === first)
        assert.ok(selected >= 0)
        return selected
      }
      if (v.side === 'corp') {
        const wanted = !asset ? partner : !target ? id : ''
        const destination = grid && asset ? site : 'new'
        const install = wanted && m.find(a => a.kind === 'play' && a.id === wanted && a.server === destination)
        const protect = !grid && orders === 1 && !ice && m.find(a =>
          a.kind === 'play' && a.server === site && a.id && catalog.cards[a.id].type === 'ice')
        const play = install || protect
        if (play) return m.indexOf(play)
        const rez = m.find(a => a.kind === 'rez' && (a.card === target ||
          a.card === asset && (!grid || exposed)))
        if (rez) return m.indexOf(rez)
      }
      const draw = v.side === 'corp' && (grid ? post > 0 : orders > 1)
      return m.indexOf(m.find(a => a.kind === (draw ? 'draw' : 'credit')) || m.find(a => a.kind === 'continue') || m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.kind === 'play' || a.pickPurpose === 'replace') {
        assert.equal(v.side, 'corp')
        if (a.kind === 'play') {
          assert.equal(g.corp.clicks, v.corp.clicks - 1)
          if (grid && a.id === id) return // The optional replacement still awaits its decision.
        } else assert.equal(g.corp.clicks, v.corp.clicks)
        const installed = a.pickPurpose === 'replace' ? id : a.id
        const server = g.servers.find(s => [...s.root, ...s.ice].some(t => t.id === installed))!
        if (installed === partner) {
          asset = server.root.find(t => t.id === partner)!.uid
          site = server.id
        } else if (installed === id) {
          assert.equal(server.id === site, grid)
          site = server.id
          target = server.root.find(t => t.id === id)!.uid
        } else {
          assert.ok(!grid && !ice && server.id === site && orders === 1)
          assert.equal(server.ice.length, 1)
          assert.equal(server.ice[0].rezzed, false)
          ice = server.ice[0].uid
        }
      } else if (a.kind === 'rez') {
        assert.ok(a.card === asset || a.card === target)
        const p = g.servers.flatMap(s => s.root).find(t => t.uid === a.card)
        assert.ok(p?.rezzed)
        assert.equal(g.corp.credits, v.corp.credits - Number(catalog.cards[p.id].cost))
        if (a.card === asset) {
          if (grid) assert.ok(exposed)
          assert.equal(p.counters.credit ?? 0, load)
          funded = true
        }
      } else if (a.pickPurpose === 'order') {
        assert.ok(target && asset && funded)
        assert.equal(v.side, 'corp')
        assert.equal(v.active, 'corp')
        assert.equal(v.actions.length, 2)
        assert.deepEqual(new Set(v.actions.map(x => x.card)), new Set([target, asset]))
        assert.ok(v.actions.every(x => x.pickPurpose === 'order' && x.trigger === 'turnStart'))
        assert.equal(a.card, conditionalFirst ? target : asset)
        const server = g.servers.find(s => s.id === site)!
        assert.ok(server.root.some(t => t.uid === target && t.rezzed))
        assert.equal(g.corp.clicks, 3)
        assert.equal(g.corp.deck.length, Math.max(0, v.corp.deck - 1))
        orders++
        if (grid) {
          const p = server.root.find(t => t.uid === asset), empty = 2 * orders === load
          assert.equal(g.corp.credits - v.corp.credits, 2 + Number(!empty || conditionalFirst))
          if (empty) {
            assert.ok(!p && g.corp.discard.some(t => t.uid === asset))
          } else {
            assert.ok(p?.rezzed)
            assert.equal(p.counters.credit, load - 2 * orders)
          }
        } else {
          assert.equal(server.ice.length, orders === 1 ? 0 : 1)
          if (orders > 1) assert.ok(ice && server.ice[0].uid === ice && !server.ice[0].rezzed)
          assert.equal(g.corp.credits - v.corp.credits, orders === 1 ? 4 : 1)
        }
      } else if (grid && target && v.phase === 'start-window' && v.active === 'corp' &&
          g.corp.deck.length + 1 === v.corp.deck) {
        // Before the campaign is rezzed and after it is gone, Expo
        // matches alone, pays nothing, then the Corp draws as usual.
        const server = g.servers.find(s => s.id === site)!
        assert.ok(server.root.some(t => t.uid === target && t.rezzed))
        assert.equal(g.corp.credits, v.corp.credits)
        assert.equal(g.corp.clicks, 3)
        if (!funded) {
          assert.ok(server.root.some(t => t.uid === asset && !t.rezzed))
          exposed = true
        } else {
          assert.equal(orders * 2, load)
          assert.ok(!server.root.some(t => t.uid === asset))
          post++
        }
      }
    },
    finish(g) {
      assert.equal(g.winner, 'runner')
      assert.ok(grid ? exposed && orders * 2 === load && post > 0 : ice && orders > 1)
    },
  }
}

const runs = trials.flatMap(t => [false, true].map(first => ({ t, first })))
const pairs = runs.map(({ t }) => pair(t))
for (const both of pairs) {
  assert.ok(lists.canPair(...both))
  for (const deck of both) assert.deepEqual(catalog.validate(deck), [])
}
if (mode === '--catalog') console.log(JSON.stringify({ conditional }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else {
  assert.ok(!mode || mode === '--tapes')
  const tape = await replay(engine, pairs, {
    seeds: runs.map(({ t }) => 'income-order/' + t.seed),
    start: i => fixture(runs[i].t, runs[i].first),
  })
  const { checked } = tape
  console.log(JSON.stringify(mode === '--tapes' ? tape : {
    games: checked.length, steps: checked.reduce((s, r) => s + r.steps, 0),
    forced: checked.reduce((s, r) => s + r.passes, 0),
    digest: createHash('sha256').update(JSON.stringify(checked)).digest('hex'),
  }))
}
