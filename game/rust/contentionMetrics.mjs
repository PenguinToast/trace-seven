// Optional native-only contention diagnostics. Keep the wire samples in
// memory, and use the same protobuf schema as the exporter to read them.
import { execFileSync } from 'node:child_process'
import { once } from 'node:events'
import { accessSync, constants } from 'node:fs'
import { createServer } from 'node:http'
import { resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export async function collect(t) {
  const target = process.env.CARGO_TARGET_DIR || fileURLToPath(new URL('./target', import.meta.url))
  const reader = resolve(target, 'release/examples/contention_metrics')
  accessSync(reader, constants.X_OK)
  const server = createServer(async (req, res) => {
    if (req.method !== 'POST' || req.url !== '/v1/metrics' || req.headers['content-type'] !== 'application/x-protobuf')
      return res.writeHead(404).end()
    const chunks = []
    let size = 0
    try {
      for await (const chunk of req) {
        size += chunk.length
        if (size > 2 * 1024 * 1024) return res.writeHead(413).end()
        chunks.push(chunk)
      }
    } catch {
      return res.destroy()
    }
    res.writeHead(200, { 'content-type': 'application/x-protobuf' }).end()
    server.emit('sample', Buffer.concat(chunks))
  })
  server.listen(0, '127.0.0.1')
  await once(server, 'listening')
  t.after(() => server.close())
  let before
  return {
    port: server.address().port,
    async sample() {
      // Wait outside the measured scenarios. Native metrics are cumulative
      // and published every ten seconds, including during idle periods.
      const signal = AbortSignal.timeout(15_000)
      const [after] = await once(server, 'sample', { signal }).catch(error => {
        if (signal.aborted) throw Error('No OTLP export in 15s. Build the server with --features native-metrics.')
        throw error
      })
      const previous = before
      before = after
      if (!previous) return
      return JSON.parse(execFileSync(reader, [], {
        input: Buffer.concat([previous, after]), encoding: 'utf8', timeout: 5000,
      }))
    },
  }
}
