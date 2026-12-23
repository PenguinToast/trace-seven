// Compare public layouts and control at each raid, without handing Rust
// any sites, rewards, previous results, reachable destinations or decks.
import { createHash } from 'node:crypto'
import { divisions, factionKeys } from '../../heist/plans.ts'
import { drawOpponent, corpDeal, profile } from '../../heist/corp.ts'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { signatures, planHeist, nextHeist, raid, emptyCollection } from '../../heist/model.ts'
import { heistDeal, report } from '../../heist/setup.ts'
import { probeHost } from '../../heist/rules.ts'
import { offerTrial } from '../../heist/drafts.ts'
import { runnerIds, mastery } from '../../heist/roster.ts'
import { equipmentFor, poolFor, availablePresets } from '../../heist/kits.ts'
import { contactIds } from '../../heist/contacts.ts'
import { district, routeChoices, nextChoices, localLift, gridShift } from '../../heist/routes.ts'
import { control } from '../../heist/systems.ts'

function status(h, opponent, key, kits, index) {
  const {attempt, sites, first, job, stage} = h
  const runner = runnerIds[index % runnerIds.length]
  const kitCount = h.attempt === 1 ? 1 : 2 + (index % 19)
  const kit = {runner, kitCount, loot:h.loot, signature:h.signature, guests:runnerIds,
    suppliers:contactIds.slice(0,index % 6), lender:h.lender}
  const cases = availablePresets({...h, ...kit})
  if (index % 2 && cases.length) kit.sideboard = cases[index % cases.length][1]
  if (kit.loot.length) kit.lead = kit.loot.at(-1)
  const state = {...h, ...kit, ...opponent, security: 1 + attempt % 4,
    response: attempt % 3 === 0 ? 2 : undefined, payload: attempt % 5 === 0 ? 'sell' : undefined}
  const deal = heistDeal(state, key)
  const offered = offerTrial(state, key)
  // report returns only changed fields. Compare the merged result.
  const scouted = job === 'hq' ? null : {
    ...(state.response && {response: state.response}), ...report(state, key, ['hq', 'rd']),
  }
  const forecast = {
    probe: probeHost(state) ?? null, trial: raid(offered)?.trial ?? null, scouted,
  }
  kits.push(kit)
  return {
    opponent, profile: profile(key, opponent.division),
    placement: corpDeal({...h, ...opponent}, createHash('sha256').update(key).digest()),
    deal, forecast,
    pool: poolFor(state), equipment: equipmentFor(state),
    route: {attempt, sites, first, job, stage}, district: district(h), choices: routeChoices(h),
    next: nextChoices(h), localLift: localLift(h), shift: gridShift(h) ?? null, control: control(h),
  }
}

const inputs = [], expected = []
const outcomes = ['off', 'stolen', 'scored', 'lost']
for (const seed of [undefined, 0, 0xabcd1234, 0xffffffff]) {
  for (let turn = 1; turn <= 64; turn++) {
    const attempt = turn === 64 ? Number.MAX_SAFE_INTEGER : turn
    const career = {...emptyCollection, attempts: attempt - 1, citySeed: seed}
    const signature = turn % 3 ? signatures[(turn - 1) % signatures.length] : Object.values(mastery)[turn % runnerIds.length]
    const contact = contactIds[turn % (contactIds.length + 1)]
    const map = planHeist(signature, 2, career, undefined, contact)
    for (const {job: entry} of routeChoices(map)) {
      const steps = [], kits = []
      let h = planHeist(signature, 2, career, entry, contact)
      const key = 'private-deal-' + inputs.length
      const last = factionKeys[turn % (factionKeys.length + 1)]
      const seen = Object.keys(divisions).filter((_, i) => (i + turn) % 5 < turn % 6)
      const opposition = Object.fromEntries(seen.map(id => [id, 0]))
      const opponent = drawOpponent(key, {...career, opposition}, last)
      const states = [status(h, opponent, key, kits, inputs.length)]
      for (let stage = 1; stage <= 3; stage++) {
        const outcome = outcomes[(turn + stage) % 4]
        const choices = nextChoices(h)
        const destination = choices.length ? choices[(turn + stage) % choices.length].job : undefined
        steps.push([destination, outcome])
        h = nextHeist({...h, bonus: outcome === 'stolen', systemScored: outcome === 'scored'},
          outcome === 'lost' ? undefined : raid(h).loot, undefined, destination)
        states.push(status(h, opponent, key, kits, inputs.length))
      }
      inputs.push({private: key, kits, last, seen, attempt, seed, signature, contact, entry, steps})
      expected.push(states)
    }
  }
}
const binary = process.env.TRACE7_HEIST_DRIVER
const result = execFileSync(binary || 'cargo', binary ? [] : ['run', '--locked', '--offline', '--quiet', '-p', 'trace7-heist', '--example', 'route_check'], {
  cwd: fileURLToPath(new URL('..', import.meta.url)), input: JSON.stringify(inputs), maxBuffer: 64 * 1024 * 1024,
})
const replies = JSON.parse(result)
assert.equal(replies.length, inputs.length)
for (let i = 0; i < replies.length; ++i) assert.deepEqual(replies[i], expected[i])
console.log('Matched', inputs.length, 'Heist routes and', inputs.length * 4, 'briefings through HQ')
