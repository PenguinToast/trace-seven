/** Fire Ballista on the Corp's turn, after Transfer of Wealth on an open HQ. */
import assert from 'node:assert/strict'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const corp: Deck = { ...decks.built, format: 'open', cards: { ...decks.built.cards, unleash: 3 } }
delete corp.cards.ping
const runner: Deck = { ...decks.docklands, format: 'open', cards: { ...decks.docklands.cards, transfer_of_wealth: 3 } }
const branches = ['decline', 'empty', 'end', 'marjanah', 'mayfly'] as const

function probe({ branch }: { branch: typeof branches[number] }) {
  assert(canPair(corp, runner) && !validate(corp).length && !validate(runner).length)
  const programs = branch === 'empty' ? [] : ['marjanah', 'mayfly']
  const plays = ['ballista', ...programs, 'transfer_of_wealth', 'unleash']
  const spec = { seed: 'unleash', index: 112, mode: 'policy' as const, limit: 70 }
  let played = 0
  const prompts: string[] = [], picks: number[] = []
  const game = trace([corp, runner], spec, ({ actions, focus, phase, rig }) => {
    const play = actions.findIndex(a => a.kind === 'play' && a.id === plays[played] && (!a.server || a.server === 'rd'))
    const purpose = actions[0].pickPurpose
    let i = 0
    if (play >= 0) {
      played++
      i = play
    } else if (purpose === 'replace') i = actions.findIndex(a => a.mode === 'decline')
    else if (focus?.id === 'ballista') {
      assert(purpose)
      prompts.push(purpose)
      if (purpose === 'fireSub') {
        assert.deepEqual(actions.map(a => a.mode), [0, 'decline'])
        i = Number(branch === 'decline')
      } else if (purpose === 'mode') {
        assert.deepEqual(actions.map(a => a.mode), ['end', 'trash'])
        i = Number(branch !== 'end')
      } else {
        assert.equal(purpose, 'trash')
        assert.deepEqual(actions.map(a => a.id), programs)
        i = actions.findIndex(a => a.id === branch)
      }
    } else {
      if (played === plays.length && phase === 'response')
        assert.deepEqual(rig.map(p => p.id), programs.filter(id => id !== branch))
      for (const kind of ['keep', 'continue', 'pass', 'credit', 'end-turn']) {
        const index = actions.findIndex(a => a.kind === kind)
        if (index >= 0) { i = index; break }
      }
    }
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (row.type !== 'step' || played !== plays.length) continue
    assert.equal(row.side, 'corp')
    assert(!row.state.run)
    if (row.phase === 'choice') assert.deepEqual(row.state.corp.other, ['unleash'])
    if (row.phase !== 'response') continue
    assert.deepEqual(prompts, branch === 'decline' || branch === 'empty' ? ['fireSub']
      : branch === 'end' ? ['fireSub', 'mode'] : ['fireSub', 'mode', 'trash'])
    assert.equal(row.state.runner.tags, 0)
    assert.equal(row.state.corp.discard.at(-1), 'unleash')
    let i = 0
    return Array.from(trace([corp, runner], { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing response after Unleash')
}

export const check = reactionCases(branches.map(branch => ({ branch })), probe)
if (import.meta.main) runCases(check)
