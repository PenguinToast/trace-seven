/** E884. Only loaded in a private verifier process built by persistent_inputs.py.
 * A different treatment may be selected between sealed generations. All
 * callers still get the original strict verdict for each complete deal. */
import { createHash } from 'node:crypto'
import { readFileSync, readSync, writeFileSync } from 'node:fs'
import { isAbsolute } from 'node:path'
import { StringDecoder } from 'node:string_decoder'
import type { auditor, Workload } from './audit.ts'

type Labels = { render: boolean; calls: number; rendered: number }
type Routes = { enabled: boolean; eligible: number; direct: number; focus: number; access: number }
type Arm = 'ordinary' | 'direct'

export function serve(create: typeof auditor, mismatch: (error: unknown) => number | undefined,
  labels: Labels, routes: Routes) {
  const report = process.argv.length === 4 && process.argv[3] === '--report-mismatch'
  if (process.argv[2] !== '--persistent' || (!report && process.argv.length !== 3))
    throw Error('Expected --persistent [--report-mismatch]')
  const reply = (value: unknown) => writeFileSync(1, JSON.stringify(value) + '\n')
  let generation = 0
  let current: { arm: Arm; cpu: NodeJS.CpuUsage; check: ReturnType<typeof auditor>; seen: Set<number> } | undefined

  function answer(line: string) {
    const request = JSON.parse(line)
    if (!request || typeof request !== 'object' || Array.isArray(request)) throw Error('Invalid audit message')
    const keys = Object.keys(request).length
    if ('workload' in request) {
      const { open, workload, arm } = request
      if (current || keys !== 3 || typeof workload !== 'string' || !isAbsolute(workload) ||
          open !== generation + 1 || (arm !== 'ordinary' && arm !== 'direct'))
        throw Error('Invalid audit opening')
      const cpu = process.cpuUsage()
      const raw = readFileSync(workload)
      const spec: Workload = JSON.parse(raw.toString('utf8').replace(/^\uFEFF/, ''))
      // The general auditor still validates the profile, decklists and seed.
      if (!spec.forced_passes || !spec.current_links || spec.structured_runs || spec.linked_choices)
        throw Error('Expected compact 9 with forced passes')
      Object.assign(routes, { enabled: arm === 'direct', eligible: 0, direct: 0, focus: 0, access: 0 })
      Object.assign(labels, { render: arm === 'ordinary', calls: 0, rendered: 0 })
      current = { arm, cpu, check: create(spec), seen: new Set() }
      generation++
      return reply({ opened: generation, schedule: createHash('sha256').update(raw).digest('hex'), arm })
    }
    if (!current) throw Error('Missing audit workload')
    if ('seal' in request) {
      if (request.seal !== generation || keys !== 1) throw Error('Invalid audit closing')
      const { arm, cpu, seen } = current
      const { eligible, direct, focus, access } = routes
      const { calls, rendered } = labels
      if (routes.enabled !== (arm === 'direct') || labels.render !== (arm === 'ordinary') ||
          direct !== (routes.enabled ? eligible : 0) || rendered !== (labels.render ? calls : 0))
        throw Error('Referee changed path during generation')
      const { user, system } = process.cpuUsage(cpu)
      current = undefined
      return reply({ sealed: generation, checked: seen.size, arm, eligible, direct, focus, access,
        labels: calls, rendered, cpuUs: user + system })
    }
    const { deal, choices, complete } = request
    if (keys !== 3 || complete !== true || !Number.isSafeInteger(deal) || current.seen.has(deal) ||
        !Array.isArray(choices) || choices.some((n: number) => !Number.isSafeInteger(n) || n < 0))
      throw Error('Invalid complete audit request')
    current.seen.add(deal)
    try {
      reply(current.check({ deal, choices, complete: true }))
    } catch (error) {
      // Match only the original audit module's TranscriptMismatch. An engine
      // exception or malformed frame must still invalidate the generation.
      const step = mismatch(error)
      if (!report || step === undefined) throw error
      reply({ deal, mismatch: step })
    }
  }

  const decoder = new StringDecoder('utf8')
  const chunk = Buffer.allocUnsafe(65536)
  let rest = ''
  for (;;) {
    const n = readSync(0, chunk, 0, chunk.length, null)
    if (!n) break
    const lines = (rest + decoder.write(chunk.subarray(0, n))).split('\n')
    rest = lines.pop()!
    for (const line of lines) answer(line)
  }
  rest += decoder.end()
  if (rest) answer(rest)
  if (current) throw Error('Unsealed audit')
}
