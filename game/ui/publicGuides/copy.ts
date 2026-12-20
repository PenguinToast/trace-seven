// Shared by the HTML renderer and the standalone guide translator. Keep
// these paragraphs out of the game's initial script and language packs.
import { guideLabels } from '../i18n/guides.ts'
import { learn, learnLabels } from './learn.ts'
import { multiplayer, multiplayerLabels } from './multiplayer.ts'
import { skirmish, skirmishLabels } from './skirmish.ts'

export const guideCopy = {
  learn: { ...learn, action: 'Open lessons' },
  skirmish: { ...skirmish, action: 'Set up a skirmish' },
  multiplayer: { ...multiplayer, action: 'Open multiplayer' },
} as const

export const labels = { ...guideLabels, ...learnLabels, ...skirmishLabels, ...multiplayerLabels }
export const guideTitle = (heading: string) => heading + ' · Trace Seven'
