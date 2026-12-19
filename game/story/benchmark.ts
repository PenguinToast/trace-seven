// One attempt per chapter on every route, advancing regardless of winner.
// Optional arguments: base seed and repetitions of the 32 routes. Use the
// same deals for each player policy and the actual chapter opponent levels.
// Decision counts include confirmations. They do not measure human playtime.
import { Match } from '../engine.ts'
import { library } from '../lists.ts'
import { choose, type Memory } from '../ai.ts'
import { chapterCount, getChapter, scenarioFor, type Flags } from './index.ts'
import { lessonFor } from './course.ts'
import { lessons } from './lessons.ts'
import { levels } from '../protocol.ts'

const [seed = 'campaign', repeats = '1'] = process.argv.slice(2).filter(arg => !arg.startsWith('--'))
const repetitions = Number(repeats)
const guided = process.argv.includes('--guided')
const legacy = process.argv.includes('--legacy')
if (!Number.isSafeInteger(repetitions) || repetitions < 1) throw Error('Expected a positive route count')
function median(list: number[]) {
  list.sort((a, b) => a - b)
  return (list[Math.floor((list.length - 1) / 2)] + list[Math.floor(list.length / 2)]) / 2
}
type Sample = {
  wins: number
  objective: number
  failed: number
  seven: number
  playerSeven: number
  flatline: number
  exhausted: number
  other: number
  turns: number[]
  decisions: number[]
}
console.log('policy,chapter,mission,deck,enemy,games,wins,objective,failed,seven,playerSeven,flatline,exhausted,other,medianRounds,medianDecisions')
for (const level of ['medium', 'hard'] as const) {
  const results = new Map<string, Sample>()
  const totals: number[] = []
  for (let route = 0; route < 32 * repetitions; route++) {
    const flags: Flags = {}
    let steps = 0,
      path = route % 32
    for (let i = 1; i <= chapterCount; i++) {
      const c = getChapter(i, flags)
      const key = [String(i).padStart(2, '0'), c.mission, c.deck, c.enemyDeck].join(',')
      const sample = results.get(key) ?? {
        wins: 0,
        objective: 0,
        failed: 0,
        seven: 0,
        playerSeven: 0,
        flatline: 0,
        exhausted: 0,
        other: 0,
        turns: [] as number[],
        decisions: [] as number[],
      }
      results.set(key, sample)
      const pair = [library[c.deck], library[c.enemyDeck]]
      if (c.side === 'runner') pair.reverse()
      // Only these three chapters had scripted openings in the original comparison.
      const script = [1, 2, 4].includes(i) ? lessonFor(c.side, i)?.key : undefined
      const lesson = guided && script ? lessons[script] : undefined
      const deal = lesson?.seed ?? seed + '/' + route + '/' + i
      const scenario = scenarioFor({ mission: c.mission, fullGame: !legacy && c.fullGame, setup: lesson?.setup })
      const g = new Match(deal, pair[0], pair[1], scenario)
      const memory: { corp: Memory; runner: Memory } = { corp: {}, runner: {} }
      let count = 0
      for (let j = 0; !g.winner; j++) {
        if (j >= 2000) throw Error('No result after 2000 moves in ' + key + ', deal ' + deal)
        const personal = g.project(c.side)
        const here = personal.decision === c.side
        const v = here ? personal : g.project(personal.decision)
        if (here) count++
        const cue = lesson?.steps[j]
        const scripted = cue?.pick(v)
        if (cue && !scripted) throw Error('Missing scripted action in ' + key + ', step ' + j)
        g.apply(v.side, scripted?.key ?? choose(v, here ? level : levels[c.level], memory[v.side], undefined, false))
      }
      if (g.winner === c.side) sample.wins++
      if (g.winner !== 'draw' && g.winCondition === 'points' && g[g.winner].points >= 7) {
        sample.seven++
        if (g.winner === c.side) sample.playerSeven++
      } else if (g.winCondition === 'missionComplete') sample.objective++
      else if (g.winCondition === 'missionBreach' || g.winCondition === 'missionDeadline') sample.failed++
      else if (g.winCondition === 'flatline') sample.flatline++
      else if (g.winCondition === 'exhaustion') sample.exhausted++
      else sample.other++
      sample.turns.push(g.turn)
      sample.decisions.push(count)
      steps += count
      if (c.choice) {
        flags[c.choice.key] = c.choice.options[path & 1].value
        path >>= 1
      }
    }
    totals.push(steps)
  }
  for (const [name, s] of [...results].sort(([a], [b]) => a.localeCompare(b))) {
    console.log([
      level, name, s.turns.length, s.wins, s.objective, s.failed, s.seven, s.playerSeven,
      s.flatline, s.exhausted, s.other, median(s.turns), median(s.decisions),
    ].join(','))
  }
  console.error({ policy: level, medianTotal: median(totals) })
}
