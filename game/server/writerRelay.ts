import { createConnection, createServer, type AddressInfo, type Socket } from 'node:net'

// Each pod's local nginx connects here. Only the current database writer
// publishes a Unix socket. Pending requests stay unread until it accepts a
// connection, so a writer handoff can delay a request without replaying it.
export async function startWriterRelay(host: string, port: number, socketPath: string) {
  const waiting = new Set<Socket>()
  const server = createServer({ pauseOnConnect: true, allowHalfOpen: true }, client => {
    waiting.add(client)
    let upstream: Socket | undefined
    let retry: NodeJS.Timeout | undefined
    const deadline = setTimeout(() => client.destroy(), 10000)
    function stopWaiting() {
      waiting.delete(client)
      clearTimeout(deadline)
      clearTimeout(retry)
    }
    client.on('error', () => client.destroy())
    client.once('close', () => {
      stopWaiting()
      upstream?.destroy()
    })
    function connect() {
      if (client.destroyed) return
      const writer = createConnection({ path: socketPath, allowHalfOpen: true })
      upstream = writer
      let connected = false
      writer.on('error', (error: NodeJS.ErrnoException) => {
        if (!connected && !client.destroyed && (error.code === 'ECONNREFUSED' || error.code === 'ENOENT')) {
          // The previous socket may have disappeared just before promotion.
          retry = setTimeout(connect, 50)
        } else {
          client.destroy()
        }
      })
      writer.once('connect', () => {
        connected = true
        stopWaiting()
        if (client.destroyed) return writer.destroy()
        client.pipe(writer).pipe(client)
      })
      writer.once('close', hadError => {
        if (connected && hadError) client.destroy()
      })
    }
    connect()
  })
  server.maxConnections = 256
  await new Promise<void>((resolve, reject) => {
    server.once('error', reject)
    server.listen(port, host, () => {
      server.removeListener('error', reject)
      resolve()
    })
  })
  return {
    port: (server.address() as AddressInfo).port,
    close() {
      const drained = new Promise<void>(resolve => server.close(() => resolve()))
      for (const client of waiting) client.destroy()
      return drained
    },
  }
}
