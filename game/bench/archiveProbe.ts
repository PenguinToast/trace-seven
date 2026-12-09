// Preloaded by the benchmark in the actual Bun server. A worker may inherit
// the preload, but only the main thread's responsiveness is measured here.
import { writeFileSync } from 'node:fs'
import { isMainThread } from 'node:worker_threads'

const output = process.env.ARCHIVE_BENCH_PROBE
if (isMainThread && output) {
  const ticks: number[] = []
  const rss: [number, number][] = []
  const period = 2
  let next = 0
  setInterval(() => {
    const time = performance.timeOrigin + performance.now()
    ticks.push(time)
    if (time >= next) {
      rss.push([time, process.memoryUsage.rss() / 1024 ** 2])
      next = time + 50
    }
  }, period).unref()
  // Keep disk I/O outside all timed requests. maxRSS includes worker threads.
  process.on('exit', () => writeFileSync(output, JSON.stringify({
    ticks, period, rss, peakMiB: process.resourceUsage().maxRSS / 1024,
  })))
}
