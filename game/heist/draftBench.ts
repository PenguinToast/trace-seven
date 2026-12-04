/** Same city, opponent, route and shuffle seed in every arm. The pilot can
 * only evaluate the two cards offered and intel it has actually earned. */
import { equip, prepare, route } from './campaignBench.ts'
import { offerTrial } from './drafts.ts'
import { dealSeed } from './deal.ts'
import { sideboardFor, startWith, validSideboard } from './kits.ts'
import { emptyCollection, leadsFor, nextHeist, offers, planHeist, runnerIds, type Heist } from './model.ts'
import { factionKeys, lineups } from './plans.ts'
import { plan, play } from './raidBench.ts'

function priority(h: Heist, id: string) {
  const plan = h.dossier?.plan
  const assets = plan === 'assets' || plan === 'broadcast'
  switch (id) {
    case 'docklands_pass': return h.job === 'warehouse' || h.scouts?.hq === null ? 9 : 7
    case 'conduit': return h.job === 'lab' || h.scouts?.rd === null || h.runner === 'shaper' ? 9 : 6
    case 'carnivore': return assets || h.runner === 'loup' ? 8 : 2
    case 'pan_weave': return plan === 'damage' ? 1 : h.scouts?.hq === null ? 8 : 4
    case 'endurance': return h.runner === 'shaper' || h.security >= 3 ? 8 : 5
    case 'malandragem': return h.job === 'relay' || h.runner === 'mercury' ? 9 : 6
    case 'swift': return h.job === 'relay' ? 8 : 5
    case 'tsakhia_bankhar_gantulga': return plan === 'damage' ? 1 : 4
    case 'stargate': return plan === 'recall' ? 2 : 5
    case 'muse': return leadsFor(h).some(k => k === 'chisel' || k === 'pichacao') ? 6 : 2
    default: return 3
  }
}

// Test the extra value of a support pin independently of taking the kit.
// Keep the paid breaker at Relay and the damage package against Retaliation.
function pairSupport(h: Heist) {
  if (h.job === 'relay' || h.dossier?.plan === 'damage') return
  const pairs: Record<string, string> = {
    swift: 'bravado', endurance: 'rigging_up', the_twinning: 'mystic_maemi',
    carnivore: 'steelskin_scarring', malandragem: 'capybara', muse: 'simulchip',
  }
  const support = pairs[h.lead!]
  if (!support) return
  const cards = sideboardFor(h)
  const board = cards.includes(support) ? startWith(cards, support) : [support, ...cards.slice(1)]
  if (validSideboard(board, h)) h.sideboard = board
}

const [prefix, count, offset = '0'] = process.argv.slice(2)
if (!prefix || !Number.isSafeInteger(+count) || +count <= 0 || !Number.isSafeInteger(+offset) || +offset < 0)
  throw Error('Usage: bun heist/draftBench.ts prefix count [offset]')

for (let i = +offset; i < +offset + +count; i++) {
  const { h: { runner, corp, signature }, seed } = plan(prefix, i)
  const division = lineups[corp][Math.floor(i / (runnerIds.length * factionKeys.length)) % 3]
  const city = { ...emptyCollection, attempts: 11 + i % 8, citySeed: dealSeed('city/' + seed) }
  for (const security of [1, 4] as const) {
    const map = planHeist(signature, security, city)
    const jobs = route(map, true)
    const cache = new Map<string, ReturnType<typeof play>>()
    for (const arm of ['site', 'trial', 'mixed', 'paired']) {
      let h: Heist = { ...map, runner, corp, division, first: jobs[0].job, job: jobs[0].job }
      const picks: string[] = []
      for (;;) {
        const ready = h.job === 'hq' ? equip(h, true, false) : prepare(h)
        ready.lead = leadsFor(h).sort((a, b) => priority(h, b) - priority(h, a))[0]
        if (arm === 'paired') pairSupport(ready)
        const key = JSON.stringify(ready)
        const end = cache.get(key) ?? play(ready, seed)
        cache.set(key, end)
        if (h.job === 'hq' || end.winCondition === 'flatline') {
          console.log(JSON.stringify({ i, security, runner, division, arm, picks, win: end.winner === 'runner',
            job: h.job, reason: end.winCondition, loot: h.loot, lead: ready.lead, turns: end.runnerTurns }))
          break
        }
        const job = jobs[h.stage]?.job
        const won = end.winner === 'runner'
        const board = won ? offerTrial(end.heist, 'offer/' + seed + '/' + h.stage) : end.heist
        const [site, trial] = offers(board)
        const next: Heist = { ...board, job: job ?? 'hq' }
        const take = trial && (arm === 'trial' || arm !== 'site' && priority(next, trial) > priority(next, site))
        if (won) picks.push(take ? 'trial' : 'site')
        h = nextHeist(board, won ? take ? trial : site : undefined, undefined, job)
      }
    }
  }
}
