import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'
import { currentTimingVersion } from '../../engine/timing.ts'
import { AssertionError } from 'node:assert'
import { probeAnswers, ruleAt } from '../matches/driver.ts'
import { currentCardPool } from '../../engine/poolVersion.ts'
import { answerCategory } from './answerCategories.mjs'
import { after, cleanup } from './constructedCases.mjs'

// Reopening the same wrong position twice can agree perfectly. In a
// separate trial, make one legal substitution and require a scenario
// assertion to notice. Never count an engine exception as evidence.
export async function checkSubstitutions(candidates) {
  const missed = []
  for (const [answer, choices] of candidates) {
    let witnessed = false
    let error
    for (const { test, move, alternatives } of choices) {
      for (const other of alternatives) {
        let submitted = 0
        let changed = false
        try {
          await probeAnswers(
            (g, key) => {
              if (
                g.cardPoolVersion !== currentCardPool ||
                g.timingVersion !== currentTimingVersion ||
                submitted++ !== move
              )
                return key
              const d = g.current
              const { choice, selection } = g.decisionState()
              const rule = ruleAt(g)
              const category = o => rule + '\t' + answerCategory(rule, o, selection, d, choice)
              const index = d.options.findIndex((_, i) => g.wireKey(i) === key)
              const replacement = d.options.findIndex(o => category(o) === other)
              if (index < 0 || category(d.options[index]) !== answer || replacement < 0)
                throw Error('Non-reproducible match choice ' + answer)
              const next = g.wireKey(replacement)
              changed = true
              return next
            },
            () => test.fn({ after, diagnostic() {} }),
          )
        } catch (e) {
          if (!changed) throw e
          // A helper missing its next button doesn't establish the result.
          const at = e.stack?.match(/(file:\/\/[^\n]+?\.ts):\d+:\d+/)
          if (e instanceof AssertionError && at?.[1] === pathToFileURL(resolve(test.file)).href) {
            witnessed = true
            break
          }
          error = e
        } finally {
          for (const fn of cleanup.splice(0).reverse()) await fn()
        }
        if (!changed) throw Error('Missing match choice ' + answer)
      }
      if (witnessed) break
    }
    if (!witnessed) {
      missed.push(answer)
      console.error('Unasserted:', answer, choices[0].test.file, error?.message ?? '')
    }
  }
  console.log('Alternative answers caught by match assertions:', candidates.size - missed.length, '/', candidates.size)
  if (!candidates.size || missed.length) process.exitCode = 1
}
