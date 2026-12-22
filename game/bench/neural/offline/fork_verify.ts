/** E1341. Referee a sparse ordered batch of auxiliary continuations. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { referee } from './fork_stop.ts'

const [work, mode] = process.argv.slice(2)
assert.ok(mode === undefined || mode === '--compact')
const check = referee(JSON.parse(readFileSync(work, 'utf8')), mode === '--compact')
const cuts: Parameters<typeof check>[0][] = JSON.parse(readFileSync(0, 'utf8'))
assert.ok(Array.isArray(cuts) && cuts.length > 0)
const receipts = cuts.map((cut, i) => {
  assert.ok(i === 0 || cut.deal > cuts[i - 1].deal)
  return check(cut)
})
process.stdout.write(JSON.stringify(receipts))
