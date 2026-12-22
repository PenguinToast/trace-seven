/** E1334. Test conditional Corp income that pauses for a draw and
 * resumes the same turn-start window. Use the E1318 staged archive.
 */
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import type { Deck } from '../../../catalog.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, lists, ext } = engine
const campaign = 'reboot_nootropics_campaign', portfolio = 'reboot_cdo_portfolio'
const own = registry.pad_campaign.when!.turnStart
const keys = (x: object) => Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort().join()
const draw = [portfolio, campaign].map(id => {
  const c = catalog.cards[id], d = registry[id]
  assert.ok(catalog.rebootIds.has(id) && c.type === 'asset' && c.side === 'corp')
  assert.equal(keys(d), 'ai,on,when')
  assert.equal(keys(d.when!), 'turnStart')
  assert.equal(d.when!.turnStart, own)
  assert.equal(keys(d.on!), 'turnStart')
  assert.equal(typeof d.on!.turnStart, 'function')
  return { id, index: ext.map.index(id), card: printData(c),
    condition: id === portfolio ? 'store_cycle' : 'larger_hq', payout: 1 }
})
assert.deepEqual(draw.map(x => x.index), [1726, 2037])

// E1328 Reboot registration with the two new assets in place of
// the earlier pair. Only the deal and selected legal actions vary.
const format = lists.library['reboot-precon-15'].format
const copies = (n: number, ...ids: string[]) => Object.fromEntries(ids.map(id => [id, n]))
const corp: Deck = {
  name: 'Reboot defense', identity: 'reboot_custom_biotics_engineered_for_success', side: 'corp', format,
  cards: copies(3, 'false_lead', 'hedge_fund', 'bastion', 'enigma', 'quandary', 'spiderweb',
    'vanity_project', 'wall_of_static', 'reboot_rototurret', 'reboot_hourglass', 'reboot_rainbow',
    'mandatory_upgrades', 'reboot_biotic_labor', portfolio, campaign),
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

assert.ok(lists.canPair(corp, runner))
for (const deck of [corp, runner]) assert.deepEqual(catalog.validate(deck), [])

// An empty CDO loads before the Corp chooses whether to draw.
// Drawing at equality can turn on Nootropics income. At a surplus
// of two, taking the same draw can enable a second, optional draw.
const settings = [
  { seed: 3, cards: 0, accept: false, extra: false },
  { seed: 3, cards: 0, accept: true, extra: false },
  { seed: 23, cards: 2, accept: false, extra: false },
  { seed: 23, cards: 2, accept: true, extra: false },
  { seed: 23, cards: 2, accept: true, extra: true },
]
const trials = settings.flatMap(t => [false, true].map(first => ({ ...t, first })))

function fixture({ cards, first, accept, extra }: typeof trials[number]): Check {
  const ids = [campaign, portfolio], uids: string[] = []
  let installs = 0, chips = 0, orders = 0, offers = 0, credit = 0, hand = 0
  const secondOffer = cards === 2 && first && accept
  const expectedGain = Number(cards > 0 || first && accept)
  return {
    choose(v) {
      const m = v.actions
      if (m[0].pickPurpose === 'order') return m.findIndex(a => a.id === (first ? portfolio : campaign))
      if (m[0].pickPurpose === 'draw') return m.findIndex(a => a.answer === (offers ? extra : accept))
      const corpSide = v.side === 'corp'
      const install = m.find(a => a.kind === 'play' && (corpSide
        ? installs < ids.length && a.id === ids[installs] && a.server === 'new'
        : chips < cards && a.id === 'akamatsu_mem_chip'))
      const drawCard = corpSide && (orders === 0 || orders >= 2)
      return m.indexOf(install || m.find(a => a.kind === 'rez') ||
        m.find(a => a.kind === (drawCard ? 'draw' : 'credit')) || m.find(a => a.kind === 'continue') || m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.kind === 'play') {
        if (v.side === 'runner') {
          assert.equal(a.id, 'akamatsu_mem_chip')
          chips++
        } else assert.equal(a.id, ids[installs++])
      } else if (a.kind === 'rez') {
        assert.equal(a.id, ids[uids.length])
        const p = g.servers.flatMap(s => s.root).find(t => t.uid === a.card)
        assert.ok(p?.rezzed)
        assert.equal(p.counters.credit ?? 0, 0)
        assert.equal(g.corp.credits, v.corp.credits - Number(catalog.cards[p.id].cost))
        uids.push(p.uid)
      } else if (a.pickPurpose === 'order' || a.pickPurpose === 'draw') {
        assert.equal(v.active, 'corp')
        assert.equal(v.side, 'corp')
        const p = g.servers.flatMap(s => s.root).find(t => t.uid === uids[1])
        assert.ok(p?.rezzed)
        if (a.pickPurpose === 'order') {
          assert.deepEqual(v.actions.map(x => [x.card, x.trigger]), uids.map(uid => [uid, 'turnStart']))
          assert.equal(a.id, first ? portfolio : campaign)
          if (orders === 1) assert.equal(offers, 1 + Number(secondOffer))
          orders++
          offers = 0
          credit = v.corp.credits
          hand = v.corp.hand.length
          assert.equal(hand - v.runner.hand.length, cards)
          assert.equal(p.counters.credit ?? 0, orders % 2)
          if (orders === 1) {
            assert.equal(g.corp.credits, credit + Number(!first && cards > 0))
            assert.equal(g.corp.hand.length, hand)
          } else if (orders === 2) {
            // Withdraw the stored credit instead of offering a draw.
            assert.equal(g.corp.credits, credit + 1 + Number(cards > 0))
            assert.equal(g.corp.hand.length, hand + 1)
          }
        } else {
          assert.equal(orders % 2, 1)
          assert.deepEqual(v.actions.map(x => x.answer), [true, false])
          assert.equal(a.answer, offers ? extra : accept)
          assert.equal(p.counters.credit, 1)
          offers++
          if (orders === 1) {
            assert.equal(g.corp.credits, credit + expectedGain)
            const pending = secondOffer && offers === 1
            // Only after both triggers finish is the mandatory draw taken.
            assert.equal(g.corp.hand.length, hand + Number(accept) + Number(offers === 2 && extra) + Number(!pending))
          }
        }
        if (orders <= 2) assert.equal(g.corp.clicks, 3)
      }
    },
    finish(g) {
      assert.equal(g.winner, 'runner')
      assert.equal(chips, cards)
      assert.ok(orders >= 3)
    },
  }
}

const pairs = trials.map((): [Deck, Deck] => [corp, runner])
if (mode === '--catalog') console.log(JSON.stringify({ draw }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else {
  assert.ok(!mode || mode === '--tapes')
  const tape = await replay(engine, pairs, {
    seeds: trials.map(t => 'income-draw/' + t.seed),
    start: i => fixture(trials[i]),
  })
  const { checked } = tape
  console.log(JSON.stringify(mode === '--tapes' ? tape : {
    games: checked.length, steps: checked.reduce((s, r) => s + r.steps, 0),
    forced: checked.reduce((s, r) => s + r.passes, 0),
    digest: createHash('sha256').update(JSON.stringify(checked)).digest('hex'),
  }))
}
