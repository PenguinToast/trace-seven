export const sides = ['corp', 'runner']
const fields = [
  'side', 'turn', 'active', 'decision', 'phase', 'window', 'winner', 'winCondition',
  'corp', 'runner', 'servers', 'rig', 'actions', 'focus', 'prompt', 'promptMessage',
  'earlyChoice', 'effectChoices', 'traceBid', 'reaction', 'run', 'runSource', 'accessing', 'centralRuns', 'successfulRun', 'lastSuccessfulRun',
  'manualWindows', 'manualFunding', 'holding', 'stops', 'reviewPrograms', 'programInstall',
  'pickHint', 'pickHintMessage', 'funding', 'naming', 'puzzleCount', 'heist',
]

// The server attaches signatures, transcripts and history after projection.
// Compare the complete actor offer including localization, except its MAC.
export function projection(view) {
  const values = Object.fromEntries(fields.filter(k => view[k] !== undefined).map(k => [k, view[k]]))
  values.actions = values.actions.map(({ key, ...action }) => action)
  return JSON.parse(JSON.stringify(values))
}
