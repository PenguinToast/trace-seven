// The rules decide how the game ended. A display caption can add details
// such as the name of a breached server without changing that decision.
export const winLabels = {
  points: 'Agenda points',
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
  superdeep_borehole: 'Superdeep Borehole',
  projectScored: 'Project scored',
  jobComplete: 'Job complete',
  bonusSecured: 'Bonus secured',
  lockdown: 'Lockdown',
} as const
export type WinCondition = keyof typeof winLabels
export type Result = { winCondition?: WinCondition; reason?: string }

// Older replays, match summaries and campaign journals saved only the
// original English caption. Keep that translation at the read boundary.
const recorded = new Map<string, WinCondition>(
  Object.entries(winLabels).map(([id, label]) => [label, id as WinCondition]),
)
export function winCondition(result: Result | string | undefined): WinCondition | undefined {
  if (typeof result !== 'string' && result?.winCondition) return result.winCondition
  const value = typeof result === 'string' ? result : result?.reason
  if (!value) return
  if (Object.hasOwn(winLabels, value)) return value as WinCondition
  return recorded.get(value) ?? (value.startsWith('Mission failed · ') ? 'missionBreach' : undefined)
}

export function standardFinish(condition?: WinCondition) {
  return condition === 'points' || condition === 'flatline' || condition === 'exhaustion'
}
