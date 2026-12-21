// Price a miss and a hit from the same seat view. Keep the prefix
// identical to the game where the unequal comparison was discovered.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'

const [fixed, first, final] = process.argv.slice(2)
const { skirmish, loadPilot } = await import(resolve(fixed, 'bench/skirmish.ts'))
const { context } = await import(resolve(first, 'ai/context.ts'))
const corp = await loadPilot(), before = await loadPilot(resolve(first, 'ai.ts'))
const after = await loadPilot(resolve(final, 'ai.ts'))
const bytes = readFileSync(new URL('../access-pairs/deals.jsonl.gz', import.meta.url))
const seed = 'access-reboot-v1-reboot-precon-26-reboot-precon-8-2', decision = 203
const deal = gunzipSync(bytes).toString().trim().split('\n').map(JSON.parse).find(d => d.seed === seed)
let input

for (const top of ['recorded', 'three blanks', 'agenda']) for (const pilot of [before, after]) {
  const played = []
  let checked = false, swapped = false
  function runner(...args) {
    const [v] = args
    const d = parseInt(v.actions[0].key, 10)
    if (d === decision) {
      assert(!context(...args.slice(0, 5)).rd?.some(Boolean))
      input ??= structuredClone(args)
      assert.deepEqual(args, input)
      checked = true
    }
    const pick = (d < decision ? before : pilot)(...args)
    if (d >= decision && v.turn === 13 && v.active === 'runner')
      played.push([pick.action.label, v.runner.credits])
    return pick
  }
  function observe(match, _, pick) {
    if (parseInt(pick.action.key, 10) !== decision - 1 || top === 'recorded') return
    const deck = match.corp.deck
    const count = top === 'agenda' ? 1 : 3
    const types = top === 'agenda' ? ['agenda'] : ['operation', 'ice']
    const put = deck.filter(p => types.includes(p.card.type) && p.card.trash == null).slice(0, count)
    assert.equal(put.length, count)
    for (const p of put) deck.splice(deck.indexOf(p), 1)
    deck.unshift(...put)
    swapped = true
  }
  const end = skirmish(seed, deal, { corp, runner }, 'hard', false, { observe })
  assert(checked)
  assert.equal(swapped, top !== 'recorded')
  console.log(JSON.stringify({ top, pilot: pilot === before ? 'first' : 'final', played, end }))
}
