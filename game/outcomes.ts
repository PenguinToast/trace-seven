import { cardName, msg } from './engine/messages.ts'

const cardWins = { superdeep_borehole: 'Superdeep Borehole' } as const

// The rules decide how the game ended. A display caption can add details
// such as the name of a breached server without changing that decision.
export const winLabels = {
  points: 'Agenda points',
  simultaneousPoints: 'Both players reached the agenda point goal',
  flatline: 'Flatline',
  exhaustion: 'R&D exhausted',
  concession: 'Concession',
  puzzleSolved: 'Puzzle solved',
  wrongGoal: 'Different win condition',
  turnEnded: 'Turn ended',
  missionComplete: 'Mission complete',
  missionBreach: 'Mission failed',
  missionDeadline: 'Mission failed · Six o’clock',
  jeitinho: 'Three assassination agendas',
  ...cardWins,
  projectScored: 'Audit agenda scored',
  jobComplete: 'Job complete',
  bonusSecured: 'Bonus secured',
  lockdown: 'Lockdown',
} as const
export type WinCondition = keyof typeof winLabels
function isCardWin(condition: WinCondition): condition is keyof typeof cardWins {
  return Object.hasOwn(cardWins, condition)
}
export function winMessage(condition: WinCondition) {
  return isCardWin(condition)
    ? cardName({ id: condition, title: cardWins[condition] })
    : msg(winLabels[condition])
}

export type Result = { winCondition?: WinCondition; reason?: string }

// Older replays, match summaries and campaign journals saved only the
// original English caption. Keep that translation at the read boundary.
const recorded = new Map<string, WinCondition>(
  Object.entries(winLabels).map(([id, label]) => [label, id as WinCondition]),
)
export function recordedWinMessage(text: string) {
  // Historical log conversion must round-trip the recorded English caption.
  if (text === 'Project scored') return msg(text)
  const condition = recorded.get(text)
  return condition && winMessage(condition)
}

export function winCondition(result: Result | string | undefined): WinCondition | undefined {
  if (typeof result !== 'string' && result?.winCondition) return result.winCondition
  const value = typeof result === 'string' ? result : result?.reason
  if (!value) return
  if (Object.hasOwn(winLabels, value)) return value as WinCondition
  if (value === 'Project scored') return 'projectScored'
  return recorded.get(value) ?? (value.startsWith('Mission failed · ') ? 'missionBreach' : undefined)
}

export function standardFinish(condition?: WinCondition) {
  return condition === 'points' || condition === 'flatline' || condition === 'exhaustion'
}
