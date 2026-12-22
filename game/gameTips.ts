export function boardJumpMessage(jumps: 'hand' | 'servers' | 'both') {
  if (jumps === 'hand') return 'Tap Hand to bring your cards into view.'
  if (jumps === 'servers') return 'Tap Servers to bring your run targets into view.'
  return 'Tap Hand or Servers to bring that part of the table into view.'
}
const jumpInstruction = 'You can still scroll. Neither spends a click.'

// IDs live on player profiles. Keep them stable when revising the copy.
export const gameTips = {
  'opponent-moves': {
    title: 'Pause after each opponent play?',
    message: 'You can inspect cards, then choose Next move when you’re ready.',
    instruction: '',
    guide: ['In games against the AI, choose Match (Menu on mobile) → Opponent moves → Step by step to pause and read each play. Next move advances only your opponent’s play. Auto turns off these pauses.'],
    keywords: 'pace auto bot step skirmish pause opponent',
  },
  'program-install': {
    title: 'Trashing programs during installation',
    message: 'When installing a program, you can trash any number of installed programs, even with memory to spare.',
    instruction: 'Tap to install as usual. To replace a program, drag onto its center and confirm.',
    pickerInstruction: 'Tap a program to install as usual, or tap ⓘ and choose “Install & trash programs…” to review first.',
    guide: [
      'Drag a program from your grip onto the center of an installed program to mark it for trashing. You can change your choices before confirming.',
      'In your grip or an install picker, tap ⓘ on the new program and choose “Install & trash programs…”. In a picker, you can also check “Choose programs to trash” before selecting a program. If an effect installs a program automatically, tap the memory meter first to review just the next program install.',
      'In Timing, set program installs to Always to choose what to trash even with memory to spare. Smart only asks when memory is short or you request a review.',
    ],
    keywords: 'overinstall over-install MU rig heap drop replace',
  },
  'card-menu': {
    title: 'Card actions at a glance',
    message: 'Use ⓘ to inspect a card, or right-click for actions. Double right-click also opens Inspect.',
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
    message: 'Choose a server as usual, or drag a run event or an installed card with a run ability onto a server that lights up.',
    instruction: '',
    guide: [],
    keywords: 'drop target attack run ability drag event',
  },
  'keyboard-hints': {
    title: 'Show keyboard shortcuts',
    message: 'Press {key} or select Show keys in the menu to see shortcuts.',
    instruction: '',
    guide: [
      'Select Show keys in Match or Menu to see shortcuts on the table. Press paired keys in order. Arrow keys move between targets, Enter chooses and Escape backs out. Change or disable them under Keyboard shortcuts.',
    ],
    keywords: 'hotkeys key bindings keyboard show keys',
  },
  discord: {
    title: 'Meet other players',
    message: 'Find a game, ask questions or share feedback on the Trace Seven Discord.',
    instruction: '',
    guide: [],
    keywords: 'community multiplayer',
  },
} as const

export type GameTipId = keyof typeof gameTips
export type TableTipId = Exclude<GameTipId, 'discord'>

export function isGameTipId(id: unknown): id is GameTipId {
  return typeof id === 'string' && Object.hasOwn(gameTips, id)
}

export function seenTips(...lists: unknown[]): GameTipId[] {
  return [...new Set(lists.flatMap(ids => Array.isArray(ids) ? ids.filter(isGameTipId) : []))].sort()
}
