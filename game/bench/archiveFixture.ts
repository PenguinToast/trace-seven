import { decks } from '../catalog.ts'
import { worlds2026 } from './worlds2026.ts'

// Use the same recording in the direct reader and WebSocket benchmarks.
export function archiveFixture() {
  if (process.env.ARCHIVE_BENCH_WORLDS === '1') {
    const worlds = worlds2026().decks
    return {
      seed: 'cold-history-67', length: 420,
      corpDeck: worlds.nrdb99046, runnerDeck: worlds['worlds26-09-runner'],
    }
  }
  return {
    seed: 'rewind-bench-2', length: 220,
    corpDeck: decks['starter-corp'], runnerDeck: decks['starter-runner'],
  }
}
