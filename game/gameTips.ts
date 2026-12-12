// IDs live on player profiles. Keep them stable when revising the copy.
export const gameTips = {
  'program-install': {
    title: 'Trashing programs during installation',
    message: 'When installing a program, you can trash any number of installed programs, even with memory to spare.',
    instruction: 'Use Inspect, the install picker or the memory meter.',
    guide: 'Inspect the new program and choose Install & trash programs… or check Choose programs to trash in the install picker. If an effect installs a program automatically, tap the memory meter first to review just the next program install.',
    keywords: 'overinstall over-install MU rig heap',
  },
} as const

export type GameTipId = keyof typeof gameTips

export function isGameTipId(id: unknown): id is GameTipId {
  return typeof id === 'string' && Object.hasOwn(gameTips, id)
}

export function seenTips(...lists: unknown[]): GameTipId[] {
  return [...new Set(lists.flatMap(ids => Array.isArray(ids) ? ids.filter(isGameTipId) : []))].sort()
}
