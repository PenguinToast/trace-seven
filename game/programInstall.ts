// Cost is the signed price before clamping. Removing an icebreaker can
// undo a discount even if the install was originally free.
export type ProgramInstall = {
  target?: string
  memory: number
  maxMemory: number
  cost: number
  credits: number
  programs: { uid: string; host?: string; memory: number; discount: number; credits: number }[]
}

export function programInstallTotals(quote: ProgramInstall, selected: readonly string[]) {
  const removed = new Set(selected)
  let { memory, cost, credits } = quote
  // Installed descendants leave with their host. Count each one once,
  // even when the Runner also selects it explicitly.
  for (const uid of removed)
    for (const program of quote.programs) if (program.host === uid) removed.add(program.uid)
  for (const program of quote.programs) {
    if (!removed.has(program.uid)) continue
    memory -= program.memory
    cost += program.discount
    credits -= program.credits
  }
  cost = Math.max(0, cost)
  return { memory, cost, credits, removed, valid: memory <= quote.maxMemory && cost <= credits }
}
