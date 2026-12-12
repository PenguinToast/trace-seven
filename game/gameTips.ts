export function boardJumpMessage(jumps: 'hand' | 'servers' | 'both') {
  if (jumps === 'hand') return 'Tap Hand to bring your cards into view.'
  if (jumps === 'servers') return 'Tap Servers to bring your run targets into view.'
  return 'Tap Hand or Servers to bring that part of the table into view.'
}
const jumpInstruction = 'This doesn’t spend a click.'

// IDs live on player profiles. Keep them stable when revising the copy.
export const gameTips = {
  'program-install': {
    title: 'Trashing programs during installation',
    message: 'When installing a program, you can trash any number of installed programs, even with memory to spare.',
    instruction: 'Use Inspect or drag the new program onto the center of the old one, then confirm.',
    guide: [
      'Drag a program from your grip onto the center of an installed program to mark it for trashing. You can change your choices before confirming.',
      'Inspect the new program and choose Install & trash programs… or check Choose programs to trash in the install picker. If an effect installs a program automatically, tap the memory meter first to review just the next program install.',
    ],
    keywords: 'overinstall over-install MU rig heap drop replace',
  },
  'card-menu': {
    title: 'Card actions at a glance',
    message: 'At the table, right-click a playable card to see its actions. Double right-click to inspect it.',
    instruction: '',
    guide: [],
    keywords: 'mouse context menu right click double inspect',
  },
  'board-jumps': {
    title: 'Jump to board area',
    message: boardJumpMessage('both'),
    instruction: jumpInstruction,
    guide: ['Hand can appear for either player. Servers appears when the Runner can run.', jumpInstruction],
    keywords: 'scroll phone landscape offscreen jump grip HQ',
  },
  'run-drag': {
    title: 'Drag to a server to run',
    message: 'Drag a run event or an installed card with a run ability onto a highlighted server.',
    instruction: '',
    guide: [],
    keywords: 'drop target attack run ability drag event',
  },
  'keyboard-hints': {
    title: 'Show keyboard shortcuts',
    message: 'Press {key} to show or hide shortcuts on the table.',
    instruction: '',
    guide: [
      'Select Show keys in Match or Menu to see shortcuts on the table. Press paired keys in order. Arrow keys move between targets, Enter chooses and Escape backs out. Change or disable them under Keyboard shortcuts.',
    ],
    keywords: 'hotkeys key bindings keyboard show keys',
  },
} as const

export type GameTipId = keyof typeof gameTips

export function isGameTipId(id: unknown): id is GameTipId {
  return typeof id === 'string' && Object.hasOwn(gameTips, id)
}

export function seenTips(...lists: unknown[]): GameTipId[] {
  return [...new Set(lists.flatMap(ids => Array.isArray(ids) ? ids.filter(isGameTipId) : []))].sort()
}

export type TipHistory = { seenTips?: GameTipId[]; tipMatches?: string[] }

// Each automatic tip can add just one match ID over the player's lifetime.
// Learning a shortcut by using it leaves that match's allowance available.
export function recordTip(history: TipHistory, id: GameTipId, match: string, learned: boolean): TipHistory | undefined {
  if (history.seenTips?.includes(id) || (!learned && history.tipMatches?.includes(match))) return
  return {
    seenTips: [...(history.seenTips ?? []), id].sort(),
    tipMatches: learned ? history.tipMatches : [...(history.tipMatches ?? []), match],
  }
}
