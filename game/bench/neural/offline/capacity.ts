/** E1422. Project only reviewed passive modifiers into an isolated native catalogue.
 * The fixtures play both historical and Reboot lists through legal moves.
 */
import assert from 'node:assert/strict'
import type { Deck } from '../../../catalog.ts'
import { openEngine, printData, replay, workload, type Check } from './catalog_oracle.ts'

const [dir, mode, ...rest] = process.argv.slice(2)
assert.ok(dir && rest.length === (mode === '--audit' ? 1 : 0))
const engine = await openEngine(dir)
const { catalog, registry, ext, lists, Match } = engine
type Mod = { mu?: number, link?: number, handSize?: number | 'hq' | 'tagged', opposingHandSize?: number }
const changes: Record<string, Mod> = {
  borrowed_satellite: { link: 1, handSize: 1 },
  box_e: { mu: 2, handSize: 2 },
  cerebral_imaging_infinite_frontiers: { handSize: 'hq' },
  chaos_theory_wunderkind: { mu: 1 },
  cybernetics_court: { handSize: 4 },
  cybernetics_division_humanity_upgraded: { handSize: -1, opposingHandSize: -1 },
  cybersolutions_mem_chip: { mu: 2 },
  dyson_mem_chip: { mu: 1, link: 1 },
  llds_memory_diamond: { mu: 1, link: 1, handSize: 1 },
  nbn_the_world_is_yours: { handSize: 1 },
  public_sympathy: { handSize: 2 },
  reboot_borrowed_satellite: { link: 1, handSize: 3 },
  reboot_box_e: { mu: 2, handSize: 2 },
  reboot_cerebral_imaging_infinite_frontiers: { handSize: 'hq' },
  reboot_chaos_theory_wunderkind: { mu: 2 },
  reboot_communalink_rollout: { opposingHandSize: 1, handSize: 'tagged' },
  reboot_cybernetics_division_humanity_upgraded: { handSize: -1, opposingHandSize: -1 },
  reboot_nbn_the_world_is_yours: { handSize: 3 },
  remote_data_farm: { handSize: 2 },
  self_destruct_chips: { opposingHandSize: -1 },
}
const keys = (x: object) => Object.keys(x).filter(k => Reflect.get(x, k) !== undefined).sort()
const capacity = Object.entries(changes).map(([id, mod]) => {
  const card = printData(catalog.cards[id]), d = registry[id], index = ext.map.index(id)
  assert.ok(index > 613 && ext.ids[index - 1] === id)
  const rollout = id === 'reboot_communalink_rollout'
  assert.deepEqual(keys(d).filter(k => k !== 'ai'), rollout ? ['mod', 'scoreEffect'] : ['mod'])
  if (rollout) assert.equal(d.scoreEffect, 'corp')
  assert.deepEqual(keys(d.mod!), keys(mod))
  for (const [k, value] of Object.entries(mod)) {
    const body = value === 'hq' ? '(g) => g.corp.credits - 5' :
      value === 'tagged' ? '(g) => isTagged(g) ? 3 : 0' : '() => ' + value
    assert.equal(String(Reflect.get(d.mod!, k)), body, id)
  }
  return { id, card, index, mod }
})
assert.equal(capacity.length, 20)

const copies = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const cyber = 'cybernetics_division_humanity_upgraded', nbn = 'nbn_the_world_is_yours'
const imaging = 'cerebral_imaging_infinite_frontiers'
const court = 'cybernetics_court', farm = 'remote_data_farm', chips = 'self_destruct_chips'
const communa = 'reboot_communalink_rollout'
function pair(prefix: string, defense: string): [Deck, Deck] {
  const format = prefix ? 'history:reboot-new_normal:' : 'unlimited'
  const base = copies('false_lead', 'vanity_project', 'hedge_fund', 'bastion', 'enigma', 'quandary',
    'spiderweb', 'wall_of_static', 'beanstalk_royalties', 'restructure', 'pad_campaign')
  const cards: Record<string, number> = { ...base }
  if (defense === nbn) {
    Object.assign(cards, prefix ? { ...copies('launch_campaign', 'reboot_rainbow', communa), false_lead: 1 }
      : copies(farm, 'launch_campaign', 'predictive_planogram', 'whitespace'))
  } else {
    Object.assign(cards, copies('adonis_campaign', chips, court))
    if (defense === imaging) {
      delete cards.false_lead
      Object.assign(cards, copies('mandatory_upgrades', 'launch_campaign'))
      if (prefix) Object.assign(cards, { false_lead: 1, reboot_rainbow: 3, reboot_hourglass: 2 })
    }
  }
  const corp: Deck = { name: 'Capacity', side: 'corp', identity: prefix + defense, format, cards }
  const runner: Deck = {
    name: 'Rig', side: 'runner', identity: prefix + 'chaos_theory_wunderkind', format,
    cards: copies('daily_casts', 'self_modifying_code', 'sure_gamble', 'access_to_globalsec',
      'akamatsu_mem_chip', 'diesel', 'quality_time', 'corroder', 'mimic',
      ...['dyson_mem_chip', 'cybersolutions_mem_chip', 'public_sympathy', 'borrowed_satellite', 'box_e']
        .map(id => prefix + id), ...prefix ? [] : ['llds_memory_diamond']),
  }
  for (const deck of [corp, runner]) assert.deepEqual(catalog.validate(deck), [], deck.identity)
  assert.ok(lists.canPair(corp, runner))
  return [corp, runner]
}

type Trial = { decks: [Deck, Deck], target: string, rig: string[] }
const trials: Trial[] = []
for (const p of ['', 'reboot_']) {
  const home = pair(p, cyber), branch = pair(p, nbn), lab = pair(p, imaging)
  const parts = Object.keys(home[1].cards).filter(id => changes[id])
  for (const id of parts) trials.push({ decks: home, target: chips, rig: [id] })
  trials.push({ decks: branch, target: p ? communa : farm, rig: [p + 'borrowed_satellite', p + 'box_e'] })
  trials.push({ decks: lab, target: court, rig: [p + 'borrowed_satellite', p + 'borrowed_satellite'] })
}
const pairs = trials.map(t => t.decks)
const covered = new Set(trials.flatMap(({ decks, target, rig }) => [...decks.map(d => d.identity), target, ...rig]))
assert.deepEqual([...covered].sort(), keys(changes))

// Search only for a starting hand, never for a winner or action trace.
function opening({ decks: [corp, runner], target, rig }: Trial, i: number) {
  for (let n = 0; n < 10000; n++) {
    const seed = 'capacity-' + i + '-' + n + '/0'
    const g = new Match(seed, corp, runner, undefined, undefined, false, corp.format)
    if (g.corp.hand.some(p => p.id === target) && rig.every(id =>
      g.runner.hand.filter(p => p.id === id).length >= rig.filter(x => x === id).length)) return seed
  }
  throw Error('Missing opening')
}

function fixture({ decks: [corp, runner], target, rig }: Trial): Check {
  let placed = false, active = false, count = 0
  const asset = target === court
  const defense = changes[corp.identity]
  const credits = new Set<number>()
  return {
    choose(v) {
      const m = v.actions
      const install = !placed && m.find(a => a.id === target && a.kind === 'play' && a.server === 'new')
      const proceed = placed && !active && (m.find(a => a.id === target && a.kind === (asset ? 'rez' : 'score')) ||
        m.find(a => a.id === target && a.kind === 'advance'))
      const build = m.find(a => a.id === rig[count] && a.kind === 'play' && count < rig.length)
      const end = v.side === 'corp' && active && count === rig.length
      return m.indexOf(install || proceed || build || m.find(a => a.kind === (end ? 'draw' : 'credit')) ||
        m.find(a => a.kind === 'continue') || m[0])
    },
    observe(g, v, selected) {
      const a = v.actions[selected]
      if (a.kind === 'play' && a.id === target) placed = true
      if (a.kind === (asset ? 'rez' : 'score') && a.id === target) {
        assert.ok(placed && !active)
        active = true
      }
      if (a.kind === 'play' && a.id === rig[count] && count < rig.length) count++
      const bonus = active ? changes[target] : {}
      const parts = rig.slice(0, count).map(id => changes[id])
      const hq = defense.handSize === 'hq' ? g.corp.credits : 5 + Number(defense.handSize)
      credits.add(g.corp.credits)
      assert.equal(g.handSize('corp'), hq + (bonus.handSize === 'tagged' ? 0 : Number(bonus.handSize ?? 0)))
      assert.equal(g.handSize('runner'), 5 + (defense.opposingHandSize ?? 0) + (bonus.opposingHandSize ?? 0)
        + parts.reduce((n, m) => n + Number(m.handSize ?? 0), 0))
      assert.equal(g.mod('link', undefined, 'runner'), parts.reduce((n, m) => n + (m.link ?? 0), 0))
      assert.equal(g.maxMemory(), 4 + changes[runner.identity].mu! + parts.reduce((n, m) => n + (m.mu ?? 0), 0))
    },
    finish(g) {
      assert.ok(active && count === rig.length && g.winner === 'runner')
      if (defense.handSize === 'hq') assert.ok(credits.size >= 2)
    },
  }
}

// Both answers see the same run. Blanking suppresses both identities
// for the entire run and the shuffle prompt. No card leaves the rig.
async function suspension() {
  const [corp, runner] = pair('', cyber)
  runner.cards = Object.fromEntries(Object.entries(runner.cards)
    .map(([id, count]) => [id === 'box_e' ? 'direct_access' : id, count]))
  assert.deepEqual(catalog.validate(runner), [])
  assert.ok(lists.canPair(corp, runner))
  const seed = 'capacity-da-362/0'
  const script = ['self_modifying_code', 'self_modifying_code', 'corroder', 'direct_access']
  return replay(engine, [[corp, runner], [corp, runner]], {
    seeds: [seed, seed],
    start(i): Check {
      let played = 0, installed = 0, entered = false, answered = false, suspended = 0
      const shuffle = i === 1
      return {
        choose(v) {
          const m = v.actions
          const next = m.find(a => a.kind === 'play' && a.id === script[played])
          const replace = m.find(a => a.pickPurpose === 'replace' && a.mode === 'decline')
          const start = m.find(a => a.mode === 'archives')
          const choice = entered && !answered && m.find(a => a.answer === shuffle)
          return m.indexOf(next || replace || start || choice ||
            m.find(a => a.kind === (answered && v.side === 'corp' ? 'draw' : 'credit')) ||
            m.find(a => a.kind === 'continue') || m[0])
        },
        observe(g, v, selected) {
          const a = v.actions[selected]
          if (a.kind === 'play') {
            assert.equal(a.id, script[played++])
            if (played === 1) installed++
            if (played === 4) assert.equal(installed, 3)
          }
          if (a.mode === 'archives') {
            assert.ok(played === 4 && !entered)
            entered = true
          }
          if (entered && !answered && a.answer !== undefined) {
            assert.equal(a.answer, shuffle)
            answered = true
          }
          const blank = played === 4 && !answered
          if (blank) suspended++
          if (a.pickPurpose === 'replace' && a.mode === 'decline') installed++
          assert.equal(g.memory(), [0, 2, 4, 5][installed])
          assert.deepEqual([g.maxMemory(), g.handSize('corp'), g.handSize('runner')],
            blank ? [4, 5, 5] : [5, 4, 4])
        },
        finish(g) {
          assert.ok(entered && answered && suspended > 1 && g.winner === 'runner')
        },
      }
    },
  })
}

if (mode === '--suspension') console.log(JSON.stringify(await suspension()))
else if (mode === '--catalog') console.log(JSON.stringify({ capacity }))
else if (mode === '--decks') console.log(JSON.stringify(workload(pairs)))
else if (mode === '--audit') console.log(JSON.stringify(await replay(engine, pairs, { auditPath: rest[0] })))
else if (mode === '--tapes') console.log(JSON.stringify(await replay(engine, pairs, {
  seeds: trials.map(opening), start: i => fixture(trials[i]),
})))
else throw Error('Expected --catalog, --decks, --tapes, --suspension or --audit PATH.json')
