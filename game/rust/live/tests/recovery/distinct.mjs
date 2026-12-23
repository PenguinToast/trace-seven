// An authenticated historical receipt is evidence about the old engine.
// It does not, by itself, check what Rust did after applying that answer.
import assert from 'node:assert/strict'
import { isDeepStrictEqual } from 'node:util'

function check(siblings, step, index) {
  const { token, pick, rank, receipt, ...facts } = step
  // Strip generator-only fields and compare what the native tests will
  // actually read. Key order and explicitly missing JS values do not count.
  for (const key of ['firstSettle', 'earlySettle', 'laterSettle', 'transferSettle']) {
    if (typeof facts[key] === 'string') delete facts[key]
  }
  const evidence = JSON.parse(JSON.stringify(facts))
  for (const sibling of siblings) {
    if (receipt !== sibling.receipt) {
      assert.ok(
        !isDeepStrictEqual(evidence, sibling.evidence),
        'Position ' +
          index +
          ' requires different outcome checks for answers ' +
          sibling.pick +
          ' and ' +
          pick,
      )
    }
  }
  siblings.push({ pick, receipt, evidence })
}

export function distinctOutcomes(record) {
  // A completed Heist can no longer choose between banking and theft.
  // raids.rs checks rejection of each old answer against settled state.
  if (record.closeRaid) return
  const answers = []
  for (const answer of record.answers ?? []) check(answers, answer, record.index)
  // Compare steps only if the entire prefix of actual commands agrees.
  // The same answer after a different prior choice need not differ here.
  const prefixes = new Map()
  for (const path of record.paths ?? []) {
    const prefix = []
    for (const step of path) {
      const key = JSON.stringify(prefix)
      if (!prefixes.has(key)) prefixes.set(key, [])
      check(prefixes.get(key), step, record.index)
      prefix.push(step.token)
    }
  }
}
