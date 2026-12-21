import test from 'node:test'
import assert from 'node:assert/strict'
import { cards, type Card } from '../../catalog.ts'
import { baseDesign } from '../../reboot.ts'
import type { Match } from '../../engine.ts'
import type { Slot } from '../../puzzles/types.ts'
import type { Action } from '../../types.ts'
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import { actions, move, reopen } from './driver.ts'
import { reachEncounter, table } from './rigBoard.ts'

const target: Record<string, string> = {
  chameleon: 'endless_eula', deus_x: 'yagura', gingerbread: 'shadow', sharpshooter: 'rototurret',
  endless_hunger: 'rototurret', vamadeva: 'vanilla', sadyojata: 'cobra',
}
const charge: Record<string, string[]> = {
  virus: ['audrey_v2', 'darwin', 'god_of_war', 'botulus', 'musaazi', 'yusuf', 'crypsis'],
  power: ['cerberus_cuj_0_h3', 'cerberus_lady_h1', 'cerberus_rex_h2', 'overmind', 'mammon', 'revolver', 'study_guide'],
}

function encounter(c: Card) {
  const design = baseDesign(c.id)
  const cutter = c.subtypes.includes('killer'), decoder = c.subtypes.includes('decoder')
  const ice = target[design] ?? (cutter ? 'rototurret' : decoder ? 'yagura' : 'endless_eula')
  const hostIce = ['knight', 'ika', 'botulus', 'living_mural', 'slap_vandal'].includes(design)
  const tool: Slot = { id: c.id,
    counters: Object.fromEntries(Object.keys(charge).filter(k => charge[k].includes(design)).map(k => [k, 3])),
    ...(design === 'cyber_cypher' && { marks: { 'server:hq': 1 } }),
    ...(design === 'matryoshka' && { hosted: [c.id] }),
    ...(design === 'baba_yaga' && { hosted: ['corroder'] }),
  }
  const rig: Slot[] = hostIce ? [] : [tool]
  if (design === 'endless_hunger') rig.push('cache')
  if (['dai_v', 'switchblade'].includes(design)) rig.push({ id: 'ghost_runner', counters: { credit: 3 } })
  const g = table(rig, { hand: ['sure_gamble', 'diesel', 'diesel'], flags: { 'mark:hq': 1 },
    ice: [{ id: ice, hosted: hostIce ? [tool] : design === 'umbrella' ? ['botulus'] : [],
      ...(c.subtypes.includes('klesha') && { counters: { virus: 1 } }) }] })
  move(g, a => a.kind === 'run' && a.server === 'hq')
  reachEncounter(g)
  if (g.decisionState().choice.choose === 'buy-subtype') move(g, a => a.answer === false)
  return g
}

function cash(g: Match) {
  return g.runner.credits + (g.rig.find(p => p.id === 'ghost_runner')?.counters.credit ?? 0)
}

// Pay non-credit costs (such as trashing a grip card), pick the last
// offered rows first, and decline unrelated optional full-break rewards.
function resolveBreak(g: Match) {
  for (let i = 0; i < 16 && g.project(g.actingSeat).phase === 'choice'; i++) {
    const opts = actions(g)
    move(g, opts.filter(a => a.subIndex !== undefined).at(-1) ??
      opts.find(a => a.mode === 'decline' || a.answer === false) ?? opts[0])
  }
}

function check(g: Match, a: Action, selected?: number[]) {
  const after = reopen(g)
  const q = a.breakQuote
  const cost = selected ? breakCost(q!, selected.length) : {
    credits: a.creditCost ?? 0,
    breakCounter: a.breakCounter ?? q?.breakCounter,
  }
  move(after, a, selected ? { breakPlan: { ice: q!.ice, subs: selected } } : undefined)
  resolveBreak(after)
  const rows = after.project('corp').events!.flatMap(e => e.kind === 'run' && e.break ? e.break.indices : [])
  const count = g.run!.subs.length
  if (selected) assert.deepEqual(rows, selected, a.label)
  else assert.equal(rows.length, Math.min(a.breakCount ?? count, count), a.label)
  // Non-repeatable quotes put the fixed cost in otherCost. Two
  // breakers get a payout after the first full break of the turn.
  const fixed = selected && q?.otherCost ? a.creditCost : 0
  const reward = rows.length < count ? 0 : a.id === 'bukhgalter' ? 2 : a.id === 'makler' ? 1 : 0
  assert.equal(cash(g) - cash(after), (fixed || cost.credits) - reward, a.label)
  if (cost.breakCounter) {
    const { type, count } = cost.breakCounter
    const held = (s: Match) => s.rig.find(p => p.id === a.id)?.counters[type] ?? 0
    assert.equal(held(g) - held(after), count, a.label)
  }
  assert.equal(new Set(rows).size, rows.length)
  if (after.run?.phase === 'encounter-ice') {
    for (const [i, row] of after.run.subs.entries())
      assert.equal(row.by?.id, rows.includes(i) ? a.id : undefined)
  }
}

for (const c of Object.values(cards)) {
  if (c.type !== 'program' || !(c.subtypes.includes('icebreaker') || c.id === 'botulus')) continue
  // Banner and Flashbang interact with ice without breaking a subroutine.
  if (['banner', 'flashbang'].includes(c.id)) continue
  test(c.id + ' settles every offered break command with its quoted price and rows', () => {
    const g = encounter(c)
    const offers = actions(g).filter(a => a.id === c.id &&
      (a.breakCount || a.breakQuote || a.dynamic === 'auto-pump-and-break'))
    assert.ok(offers.length, 'No break on ' + g.servers[0].ice[0].id)
    for (const a of offers) {
      const q = a.breakQuote
      if (!q || a.breakCount) check(g, a)
      if (!q) continue
      for (const n of new Set([1, q.max])) {
        const selection = q.eligible.slice(-n)
        if (canBreak(q, selection)) check(g, a, selection)
      }
    }
  })
}

test('Banner suppresses end-the-run while Flashbang derezzes the sentry without a break', () => {
  for (const id of ['banner', 'flashbang']) {
    const suppress = id === 'banner'
    const g = table([id], { ice: [suppress ? 'vanilla' : 'rototurret'] })
    move(g, a => a.kind === 'run' && a.server === 'hq')
    move(g, a => a.id === id && a.dynamic !== 'pump')
    if (suppress) move(g, a => a.kind === 'continue')
    assert.equal(g.servers[0].ice[0].rezzed, suppress)
    assert.equal(g.run?.phase, 'movement')
    assert.equal(g.runner.credits, suppress ? 22 : 18)
    assert.ok(!g.project('corp').events!.some(e => e.kind === 'run' && e.break))
  }
})

for (const [id, ice, price] of [
  ['adept', 'endless_eula', 2], ['adept', 'rototurret', 2], ['sage', 'endless_eula', 2], ['sage', 'yagura', 2],
  ['euler', 'yagura', 0], ['penrose', 'endless_eula', 1], ['utae', 'yagura', 1], ['odore', 'rototurret', 0],
] as const) {
  test(id + ' can choose a single row on ' + ice + ' with its alternate interface', () => {
    const virtual = id === 'utae' || id === 'odore'
    const rig = virtual ? ['dreamnet', 'the_twinning', 'cookbook'] : []
    const g = table(rig, { hand: [id], ice: [ice] })
    move(g, a => a.id === id)
    move(g, a => a.kind === 'run' && a.server === 'hq')
    const alt = actions(g).find(a => a.breakCount === 1 && a.creditCost === price &&
      (id !== 'utae' || a.abilityMode === 'virtual'))
    assert.ok(alt)
    check(g, alt)
    if (alt.breakQuote) check(g, alt, [1])
  })
}
