import { nextHeist, type Heist } from '../../heist/model.ts'

// When a test only needs Headquarters, mark all remaining jobs as misses.
// Use real transitions so both layouts have the correct stage and systems.
export function toHeadquarters(start: Heist) {
  let h = start
  while (h.job !== 'hq') h = nextHeist(h)
  return h
}
