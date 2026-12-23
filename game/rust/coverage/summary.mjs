// A helper can serve many registrations and a registration can produce many
// variants. Roll up only after reviewing each assertion on its own path.
function aggregate(rows) {
  const sites = new Map(), locations = new Set()
  let checks = 0, placeholders = 0, unresolved = 0
  for (const row of rows) {
    if (!sites.has(row.ts)) sites.set(row.ts, { reviewed: false, pending: false })
    const site = sites.get(row.ts)
    for (const target of row.assertions.length ? row.assertions : [row]) {
      if (target.status !== 'open' && target.status !== 'unresolved') {
        site.reviewed = true
        continue
      }
      site.pending = true
      if (target.status === 'unresolved') unresolved++
      if (target === row) placeholders++
      else {
        checks++
        locations.add(target.at)
      }
    }
  }
  let complete = 0, partial = 0, untouched = 0
  for (const site of sites.values()) {
    if (!site.pending) complete++
    else if (site.reviewed) partial++
    else untouched++
  }
  return { sites: sites.size, complete, partial, untouched,
    openLocations: locations.size, checks, placeholders, unresolved }
}

export function bySuite(rows) {
  const suites = Map.groupBy(rows, row => {
    const parts = row.ts.split('/')
    return parts.length > 2 ? parts[1] : 'root'
  })
  const result = {}
  for (const name of [...suites.keys()].sort()) result[name] = aggregate(suites.get(name))
  result.total = aggregate(rows)
  return result
}
