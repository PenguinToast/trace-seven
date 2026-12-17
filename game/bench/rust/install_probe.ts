/**
 * Isolate Corp installs in short differential traces, using synthetic six-card
 * Corp decks to guarantee the target reaches HQ on the first turn. The Runner
 * then runs the target's server. These are intentionally truncated prefixes.
 *
 * From bench/rust, after cargo build --offline --locked
 * node --experimental-strip-types install_probe.ts | target/debug/trace7-sim verify -
 * Check prefixSteps === steps and zero unsupported or mismatched prefixes.
 */
import { once } from 'node:events'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { matchups } from '../neural/decks.ts'
import { trace } from './oracle.ts'

function installPolicy(id: string, server: string) {
  let installed = false
  return (v: View) => {
    const find = (kind: string) => v.actions.findIndex(a => a.kind === kind)
    if (v.phase === 'mulligan') return find('keep')
    if (v.phase === 'action') {
      if (v.side === 'corp') {
        if (!installed) {
          const i = v.actions.findIndex(a => a.kind === 'play' && a.id === id && a.server === server)
          if (i < 0) throw Error('Missing install for ' + id + ' into ' + server)
          installed = true
          return i
        }
        const advance = v.actions.findIndex(a => a.kind === 'advance' && a.id === id)
        if (advance >= 0) return advance
        const credit = find('credit')
        if (credit >= 0) return credit
      } else {
        const target = server === 'new' ? 'remote1' : server
        const run = v.actions.findIndex(a => a.kind === 'run' && a.server === target)
        if (run >= 0) return run
      }
    }
    const pass = find('continue')
    return pass >= 0 ? pass : 0
  }
}

async function main() {
  const [corp, runner] = matchups('starter')[0]
  let index = 0
  for (const { id, type } of Object.values(cards)) {
    if (!['agenda', 'asset', 'ice', 'upgrade'].includes(type)) continue
    const targets = type === 'ice' ? ['hq', 'archives', 'new'] :
      ['the_red_room', 'flagship'].includes(id) ? ['hq'] : ['new']
    for (const server of targets) {
      const mini = { ...corp, cards: { hedge_fund: 3, government_subsidy: 2, [id]: 1 } }
      const seed = 'inert/' + id + '/' + server
      const rows = trace([mini, runner], { index: index++, seed, mode: 'economy', limit: 29 }, installPolicy(id, server))
      for (const row of rows) {
        const data = row.type === 'game' ? { ...row, mode: 'install' } : row
        if (!process.stdout.write(JSON.stringify(data) + '\n')) await once(process.stdout, 'drain')
      }
    }
  }
}

if (import.meta.main) await main()
