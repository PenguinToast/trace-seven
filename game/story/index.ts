import type { MissionId, MissionSetup } from '../types.ts'
import { storyContext, type Chapter, type Flags } from './script.ts'
import { wrongMedic } from './chapters/01.ts'
import { aCityInTheDark } from './chapters/02.ts'
import { aPrivateNumber } from './chapters/03.ts'
import { theLastWindow } from './chapters/04.ts'
import { aRoomWithASwitch } from './chapters/05.ts'
import { theSeventhCall } from './chapters/06.ts'
import { aPricePerPair } from './chapters/07.ts'
import { threeThingsOfMyOwn } from './chapters/08.ts'
import { iveGotHim } from './chapters/09.ts'
import { secondShift } from './chapters/10.ts'

export { cast, illustrations, type Chapter, type Flags, type Line } from './script.ts'

export const storyVersion = 'second-shift.4'

// Chapter numbers and mission IDs are persisted. Keep this order stable.
const chapters = [
  wrongMedic,
  aCityInTheDark,
  aPrivateNumber,
  theLastWindow,
  aRoomWithASwitch,
  theSeventhCall,
  aPricePerPair,
  threeThingsOfMyOwn,
  iveGotHim,
  secondShift,
] as const
export const chapterCount = chapters.length

export function getChapter(number: number, flags: Flags = {}, winReason?: string): Chapter {
  if (!Number.isInteger(number) || number < 1 || number > chapterCount)
    throw new RangeError('Chapter must be between 1 and ' + chapterCount + '.')
  return chapters[number - 1](storyContext(flags, winReason))
}

// Keep the story milestone even when the match uses only ordinary rules.
// The same selection on a saved brief preserves the rules of older deals.
export function scenarioFor({ mission, fullGame, setup }: {
  mission?: MissionId; fullGame?: boolean; setup?: MissionSetup
}) {
  if (mission && !fullGame) return { mission, setup }
  if (!mission && setup) return { setup }
}
