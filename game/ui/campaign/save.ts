import { storyVersion, type Flags } from '../../story/index.ts'
import { campaignId, type Brief } from '../../protocol.ts'
import { uid } from '../storage.ts'

export type Save = {
  number: number
  flags: Flags
  outcomes?: Partial<Record<number, string>>
  line: number
  phase: 'opening' | 'brief' | 'closing' | 'choice' | 'response' | 'end'
  id: string
  edition?: string
}
export function isCurrentChapter(save: Save, game: Brief) {
  return game.campaign === campaignId && game.runId === save.id && game.chapter === save.number
}

// Practice wins and later retries must not rewrite the journal for this run.
export function finishChapter(save: Save, reason?: string): Save {
  return {
    ...save,
    edition: storyVersion,
    phase: 'closing',
    line: 0,
    outcomes: { ...save.outcomes, [save.number]: reason },
  }
}
export const fresh = (): Save => ({
  edition: storyVersion,
  number: 1,
  flags: {},
  line: 0,
  phase: 'opening',
  id: campaignId + '-' + uid().slice(0, 32),
})
