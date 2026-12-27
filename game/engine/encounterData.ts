export type PrintedCap = { limit: number; server?: string; advancement?: number }

export function printedCap(rule: PrintedCap | undefined, server?: string, advancement = 0) {
  if (!rule || (rule.server && rule.server !== server) || advancement < (rule.advancement ?? 0)) return Infinity
  return rule.limit
}
