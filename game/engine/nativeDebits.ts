import type { Allocation } from './payments.ts'
import type { Piece } from './api.ts'
import { def, sub } from './pieces.ts'
import { buffer, run, type Account } from './nativePayments.ts'

const runCredit = 1, pool = 2, event = 4, recurring = 8, stealth = 16, selfTrash = 32, forfeits = 64

export function nativeAdvice(g: Allocation['g'], payment: Allocation['payment'], accounts: Account[],
  at: number, owed: number, running: boolean, warning: string | undefined, bonuses: Piece[], reserve: boolean) {
  const install = payment.purpose === 'install' && payment.side === 'runner' && g.timingVersion >= 8
    ? payment.target : undefined
  const earns = install && def(install).creditReward
  const width = 5 + bonuses.length
  // Rule callbacks can make nested queries, so do not share this scratch
  // buffer with them. A column per reward tracks each independent copy.
  const length = 9 + width * accounts.length
  const words = earns || bonuses.length ? new Float64Array(length) : buffer(length)
  words[0] = at
  words[1] = owed
  words[2] = g.timingVersion
  words[3] = Number(running)
  words[4] = Number(payment.purpose === 'install')
  words[5] = Number(reserve)
  words[6] = Number(!!warning)
  words[7] = bonuses.length
  for (let i = 0; i < accounts.length; i++) {
    const { source, total, used } = accounts[i]
    const slot = 9 + i * width
    words[slot] = total
    words[slot + 1] = used
    if (typeof source === 'string') {
      words[slot + 2] = source === 'run' ? runCredit : pool
      continue
    }
    const rule = def(source)
    const installed = source.zone === 'installed'
    words[slot + 2] = (source.card.type === 'event' ? event : 0) | (rule.recurring ? recurring : 0) |
      (sub(source, 'stealth') ? stealth : 0) | (rule.empty?.subEffect?.selfTrash ? selfTrash : 0) |
      (installed && install && earns?.(g, install, source) ? forfeits : 0)
    words[slot + 3] = rule.creditUpkeep ?? 0
    if (installed) for (const [j, bonus] of bonuses.entries())
      words[slot + 5 + j] = Number(!!def(bonus).creditReward!(g, bonus, source))
  }
  run('advice', words, length)
  const split = new Map<Account, number>()
  const rewards = new Map<Account, string[]>()
  for (let i = at; i < accounts.length; i++) {
    const slot = 9 + i * width
    if (words[slot + 4]) split.set(accounts[i], words[slot + 4])
    for (let j = 0; j < bonuses.length; j++) {
      if (!words[slot + 5 + j]) continue
      const ids = rewards.get(accounts[i]) ?? []
      if (!ids.includes(bonuses[j].id)) ids.push(bonuses[j].id)
      rewards.set(accounts[i], ids)
    }
  }
  return { split, warning, rewards, ask: !!words[8] }
}

const companion = 128, installed = 256, hardware = 512, program = 1024

export function nativeDebit(g: Allocation['g'], payment: Allocation['payment'], accounts: Account[], running: boolean) {
  const length = 4 + 4 * accounts.length
  const words = buffer(length)
  words[0] = payment.amount
  words[1] = Number(payment.side === 'runner')
  words[2] = Number(running)
  for (let i = 0; i < accounts.length; i++) {
    const { source, total, used } = accounts[i]
    const slot = 4 + i * 4
    words[slot] = total
    words[slot + 1] = used
    if (typeof source === 'string') {
      words[slot + 2] = source === 'run' ? g.run?.credits ?? NaN : g[payment.side].credits
      words[slot + 3] = source === 'run' ? runCredit : pool
    } else {
      words[slot + 2] = source.counters.credit
      words[slot + 3] = !used ? 0 : (sub(source, 'stealth') ? stealth : 0) |
        (sub(source, 'companion') ? companion : 0) | (source.zone === 'installed' ? installed : 0) |
        (source.card.type === 'hardware' ? hardware : source.card.type === 'program' ? program : 0)
    }
  }
  run('debit', words, length)
  for (let i = 0; i < accounts.length; i++) accounts[i].total = words[6 + i * 4]
  const flags = words[3]
  return {
    outside: !!(flags & runCredit), poolEmpty: !!(flags & pool), stealth: !!(flags & stealth),
    companion: !!(flags & companion), installed: !!(flags & installed),
    hardware: !!(flags & hardware), program: !!(flags & program),
  }
}
