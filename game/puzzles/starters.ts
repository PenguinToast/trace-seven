import type { Translate } from '../engine/messageFormat.ts'
import type { Side } from '../types.ts'
import { currentSolutionVersion, type PublishedPuzzle } from './types.ts'
import { currentCardPool } from '../engine/poolVersion.ts'

// The seed is independent of the title and stays the same through every edit.
export function blank(side: Side, t: Translate): PublishedPuzzle {
  const corp = { identity: 'haas_bioroid_precision_design', credits: 5 }
  const runner = { identity: 'barry_baz_wong_tri_maf_veteran', credits: 5 }
  const seed = crypto.getRandomValues(new Uint32Array(4)).join('-')
  return {
    id: 'draft-' + seed,
    solutionVersion: currentSolutionVersion,
    solutionPool: currentCardPool,
    title: t('New puzzle'),
    side,
    corp,
    runner,
    difficulty: 1,
    art: side === 'corp' ? corp.identity : runner.identity,
    clicks: side === 'runner' ? 4 : 3,
    turns: 1,
    target: { kind: side === 'runner' ? 'steal' : 'score' },
    hints: ['', ''],
    insight: '',
    moves: [],
  }
}

export function sample(side: Side, t: Translate, names = (text: string) => text): PublishedPuzzle {
  const p = blank(side, t)
  p.corp.hand = ['hedge_fund']
  p.corp.deck = ['hedge_fund', 'maskirovka', 'offworld_office', 'hedge_fund']
  p.runner.hand = ['sure_gamble', 'creative_commission', 'mayfly']
  p.runner.deck = ['unity', 'endurance', 'fermenter']
  p.rig = ['cleaver', 'unity']
  p.servers = [
    { id: 'hq', ice: ['kessleroid'] },
    { id: 'remote1', ice: ['maskirovka'], root: ['offworld_office'] },
  ]
  p.art = 'offworld_office'
  if (side === 'runner') {
    p.title = t('First breach')
    p.clicks = 2
    p.target = { kind: 'steal', card: p.art, server: 'remote1' }
    p.hints = [t('Check the ice type.'), t('1₡ breaks up to 2 barrier subroutines')]
    p.insight = names(t('This barrier can end the run. Spend 1 credit to break it with Cleaver.'))
  } else {
    p.title = t('Final advance')
    p.clicks = 1
    p.target = { kind: 'score', card: p.art, server: 'remote1' }
    p.servers[1].root = [{ id: p.art, counters: { advancement: 3 } }]
    p.hints = [t('4 advancement counters to score'), t('Advance the agenda you want to score this turn.')]
    p.insight = names(t(
      'Spend 1 click and 1 credit to place an advancement counter on an agenda. Once it has enough counters, you can score it for free on your turn. Offworld Office needs 4 counters and is worth 2 agenda points.'
    ))
  }
  return p
}
