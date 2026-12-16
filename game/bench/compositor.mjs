// PipelineReporter begins at a compositor slot and ends at delivery for
// presented states. One slot can fork, and one delivery can finish several
// reports. Count outcomes by slot and delivery intervals by timestamp.
export function compositor(events) {
  const pending = new Map(), sources = new Map()
  const reports = events.filter(e => e.name === 'PipelineReporter').sort((a, b) => a.ts - b.ts)
  for (const e of reports) {
    const id = e.id2?.local ?? e.id
    const frame = e.args?.frame_reporter
    if (frame && e.ph === 'b') {
      const key = frame.layer_tree_host_id + '/' + frame.frame_source
      if (!sources.has(key)) sources.set(key, { slots: new Map(), deliveries: [] })
      const { slots, deliveries } = sources.get(key)
      const seq = frame.frame_sequence
      if (!slots.has(seq)) slots.set(seq, { ts: e.ts, states: new Set() })
      const slot = slots.get(seq)
      slot.states.add(frame.state)
      if (frame.affects_smoothness) slot.affectsSmoothness = true
      if (frame.state.startsWith('STATE_PRESENTED')) pending.set(id, { deliveries, seq })
    } else if (e.ph === 'e' && pending.has(id)) {
      const { deliveries, seq } = pending.get(id)
      pending.delete(id)
      const prev = deliveries.at(-1)
      // Forks can finish a few microseconds apart for the same update.
      if (prev && e.ts - prev.ts < 200) {
        prev.first = Math.min(prev.first, seq)
        prev.last = Math.max(prev.last, seq)
      } else deliveries.push({ ts: e.ts, first: seq, last: seq })
    }
  }
  const frames = [], gaps = []
  for (const { slots, deliveries } of sources.values()) {
    for (const slot of slots.values()) frames.push(slot)
    for (let i = 1; i < deliveries.length; i++) {
      const a = deliveries[i - 1], b = deliveries[i]
      // Do not join two bursts across idle or unreported slots. A dropped
      // slot is a requested update and contributes to the gap.
      let active = true
      for (let seq = a.last + 1; seq < b.first; seq++) {
        const states = slots.get(seq)?.states
        if (!states || states.size === 1 && states.has('STATE_NO_UPDATE_DESIRED')) {
          active = false
          break
        }
      }
      if (active) gaps.push({ ts: a.ts, us: b.ts - a.ts })
    }
  }
  return { frames, gaps }
}

// Assign a crossing interval to the action in which it began. Thresholds
// compare raw microseconds. In headless Chrome this is compositor cadence.
export function gapStats(intervals) {
  const times = intervals.map(g => g.us).sort((a, b) => a - b)
  return {
    deliveryIntervals: times.length,
    over16_7ms: times.filter(t => t > 16700).length,
    // A three-slot gap at 120 Hz often measures 24.999 ms.
    atLeast24_5ms: times.filter(t => t >= 24500).length,
    atLeast25ms: times.filter(t => t >= 25000).length,
    atLeast50ms: times.filter(t => t >= 50000).length,
    p95GapMs: times.length ? times[Math.ceil(times.length * .95) - 1] / 1000 : null,
    maxGapMs: times.length ? times.at(-1) / 1000 : null,
  }
}
