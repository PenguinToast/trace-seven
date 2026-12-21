/** Legal Reboot compact-9 replay. Require both prior supplemental tables.
 * bun --no-env-file --no-install bench/neural/offline/catalog_reboot.ts MAIN_GAME --catalog
 * The scripted openings only test mechanics. Fresh policy samples use
 * --decks and --audit PATH.json, with neither target selection nor a script.
 */
import assert from 'node:assert/strict'
import type { Deck } from '../../../catalog.ts'
import type { Action, View } from '../../../types.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, ext, lists } = engine

// These are reviewed rules, never inferred from displayed words. Several
// unchanged historical prints are members of the Reboot pool in their own
// right. Do not normalize their IDs or manufacture Reboot aliases.
const effects = {
  access_to_globalsec: 'link_1',
  akamatsu_mem_chip: 'mu_1',
  beanstalk_royalties: 'gain_3',
  diesel: 'draw_3',
  mandatory_upgrades: 'corp_click',
  quality_time: 'draw_5',
  reboot_biotic_labor: 'gain_clicks_2',
  reboot_cybersolutions_mem_chip: 'mu_2',
  reboot_dyson_mem_chip: 'mu_1_link_1',
  reboot_public_sympathy: 'hand_size_2',
  restructure: 'gain_15',
} as const
const keys = (o: object) => Object.keys(o).filter(k => Reflect.get(o, k) !== undefined).sort().join()
const reboot = Object.entries(effects).map(([id, effect]) => {
  const d = registry[id], card = printData(catalog.cards[id]), index = ext.map.index(id)
  assert.ok(index > 613 && (catalog.historicalIds.has(id) || catalog.rebootIds.has(id)))
  if (d.mod) {
    assert.equal(keys(d), 'mod')
    const field = effect === 'corp_click' ? 'clicks' : effect === 'hand_size_2' ? 'handSize'
      : effect === 'link_1' ? 'link' : effect === 'mu_1_link_1' ? 'link,mu' : 'mu'
    assert.equal(keys(d.mod), field)
    assert.ok(field.split(',').every(k => typeof d.mod![k] === 'function'))
  } else {
    assert.equal(keys(d), card.side === 'corp' ? 'ai,play' : 'play')
    assert.equal(typeof d.play, 'function')
    assert.ok(effect.startsWith('draw_') || effect.startsWith('gain_'))
  }
  return { id, index, card, effect }
})
assert.equal(reboot.length, 11)
assert.deepEqual(reboot.map(c => c.index), [622, 642, 722, 944, 1366, 1622, 1692, 1778, 1813, 2094, 2304])

const format = lists.library['reboot-precon-15'].format
assert.equal(format, 'history:reboot-new_normal:')
const copies = (n: number, ...ids: string[]) => Object.fromEntries(ids.map(id => [id, n]))
const corp: Deck = {
  name: 'Reboot defense', identity: 'reboot_custom_biotics_engineered_for_success', side: 'corp', format,
  cards: copies(3, 'false_lead', 'hedge_fund', 'bastion', 'enigma', 'quandary', 'spiderweb',
    'vanity_project', 'wall_of_static', 'reboot_rototurret', 'reboot_hourglass', 'reboot_rainbow',
    'mandatory_upgrades', 'reboot_biotic_labor', 'beanstalk_royalties', 'restructure'),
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
const registered = new Set<string>()
for (const deck of [corp, runner]) {
  assert.deepEqual(catalog.validate(deck), [])
  const physical = ext.map.registration(deck)
  assert.equal(physical.identity, ext.map.index(deck.identity))
  assert.equal(physical.cards.reduce((n, [, amount]) => n + amount, 0), 45)
  for (const id of [deck.identity, ...Object.keys(deck.cards)]) {
    assert.equal(ext.ids[ext.map.index(id) - 1], id)
    registered.add(id)
  }
}
assert.equal(registered.size, 39)
assert.ok(reboot.every(c => registered.has(c.id)))
assert.equal([...registered].filter(id => catalog.historicalIds.has(id)).length, 15)
assert.equal([...registered].filter(id => catalog.rebootIds.has(id)).length, 19)

const targets = [
  ...Object.keys(effects).map(id => [id]),
  ['mandatory_upgrades', 'mandatory_upgrades'],
  ['reboot_biotic_labor', 'beanstalk_royalties', 'restructure'],
  ['akamatsu_mem_chip', 'reboot_cybersolutions_mem_chip', 'reboot_dyson_mem_chip'],
  ['access_to_globalsec', 'reboot_dyson_mem_chip', 'reboot_public_sympathy'],
]
const openings = [9, 0, 0, 1, 1, 1, 7, 2, 6, 11, 12, 112, 28, 33, 64]
assert.equal(targets.length, openings.length)
const pairs = Array.from({ length: 15 }, (): [Deck, Deck] => [structuredClone(corp), structuredClone(runner)])

// Keep both starting hands. Play the indicated cards, gathering credits
// only as needed, then exhaust R&D. No scripted trace enters the learner.
function fixture(ids: string[]): Check {
  const agenda = ids[0] === 'mandatory_upgrades'
  let cursor = 0, installed = false, scoredTurn = 0, checked = 0
  let link = 0, memory = 4, hand = 5
  return {
    choose(v: View) {
      const m = v.actions, target = ids[cursor], defense = v.side === 'corp'
      let a: Action | undefined
      if (target && defense && agenda && installed) a = m.find(x => x.kind === 'score' && x.id === target)
      if (v.phase === 'action') {
        if (target && v.side === catalog.cards[target].side)
          a ??= m.find(x => x.id === target && x.kind === (installed ? 'advance' : 'play'))
        a ??= m.find(x => x.kind === (defense && cursor === ids.length ? 'draw' : 'credit'))
      }
      return m.indexOf(a ?? m.find(x => x.kind === 'continue') ?? m[0])
    },
    observe(g, v, selected) {
      if (agenda && cursor > checked && v.active === 'corp' && v.turn > scoredTurn) {
        assert.equal(v.corp.clicks, 3 + cursor)
        checked = cursor
      }
      const a = v.actions[selected], id = ids[cursor]
      if (!id || a.id !== id) return
      if (agenda && a.kind === 'score') {
        assert.ok(installed)
        installed = false
        scoredTurn = v.turn
        assert.equal(g.corp.points, 2 * ++cursor)
      } else if (a.kind === 'play') {
        if (agenda) {
          assert.ok(!installed)
          installed = true
          return
        }
        const before = v[v.side], after = g[v.side], c = catalog.cards[id]
        const effect = effects[id as keyof typeof effects]
        const gain = effect === 'gain_3' ? 3 : effect === 'gain_15' ? 15 : 0
        const draw = effect === 'draw_3' ? 3 : effect === 'draw_5' ? 5 : 0
        assert.equal(after.clicks, before.clicks - 1 + (effect === 'gain_clicks_2' ? 2 : 0), id)
        assert.equal(after.credits, before.credits - Number(c.cost) + gain, id)
        assert.equal(after.hand.length, before.hand.length - 1 + draw, id)
        if (c.type === 'resource' || c.type === 'hardware') {
          assert.ok(g.rig.some(p => p.id === id), id)
          if (effect === 'link_1' || effect === 'mu_1_link_1') link++
          if (effect === 'mu_1' || effect === 'mu_1_link_1') memory++
          if (effect === 'mu_2') memory += 2
          if (effect === 'hand_size_2') hand += 2
          assert.equal(g.mod('link', undefined, 'runner'), link, id)
          assert.equal(g.maxMemory(), memory, id)
          assert.equal(g.handSize('runner'), hand, id)
        }
        cursor++
      }
    },
    finish(g) {
      assert.equal(cursor, ids.length, ids.join())
      assert.equal(g.winner, 'runner')
      if (agenda) assert.equal(checked, ids.length)
    },
  }
}

// This menu used to group the entire prefix before every later print.
// Keep both identical copies in stack order, then select a Reboot program.
function mixedSearch(): Check {
  const rest = fixture([])
  let searched = false
  return {
    choose(v) {
      if (searched) return rest.choose(v)
      const m = v.actions
      const target = m.find(a => a.kind === 'select' && a.id === 'reboot_aurora')
      const activate = m.find(a => (a.kind === 'play' || a.kind === 'ability') && a.id === 'self_modifying_code')
      return m.indexOf(target ?? activate ?? m.find(a => a.kind === 'end-turn') ??
        m.find(a => a.kind === 'continue') ?? m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.kind !== 'select' || a.id !== 'reboot_aurora') return
      assert.ok(!searched)
      assert.deepEqual(v.actions.map(a => a.id), ['corroder', 'mimic', 'reboot_aurora',
        'reboot_force_of_nature', 'reboot_gingerbread', 'reboot_peacock',
        'self_modifying_code', 'self_modifying_code', undefined])
      assert.equal(v.actions.at(-1)?.kind, 'choice')
      assert.ok(g.rig.some(p => p.id === a.id))
      searched = true
    },
    finish(g) {
      assert.ok(searched)
      rest.finish(g)
    },
  }
}

if (mode === '--catalog') console.log(JSON.stringify({ reboot }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else if (mode === '--tapes') {
  const seeds = openings.map((n, i) => 'probe-reboot-' + n + '/' + i)
  seeds.push('probe-reboot-14/15')
  const scripts = pairs.concat([[structuredClone(corp), structuredClone(runner)]])
  console.log(JSON.stringify(await replay(engine, scripts, {
    seeds, start: i => i < pairs.length ? fixture(targets[i]) : mixedSearch(),
  })))
} else throw Error('Expected --catalog, --decks, --tapes or --audit PATH.json')
