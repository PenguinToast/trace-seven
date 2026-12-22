import type { GameSocket, Request } from './channel.ts'
import type { FrameRoute } from './commands.ts'
import { traceDisconnected } from './tracing.ts'
import type { Handlers } from './transport.ts'

// Admission and its accounting belong to each listener. Once admitted,
// every command waits for this socket's prior reply outside both shared
// queues. Shutdown must see even the jobs still waiting for that reply.
export function socketQueue(handlers: Handlers, ws: GameSocket, req: Request, queued: Set<Promise<void>>) {
  let prior: { done: Promise<void>; op: FrameRoute['op'] } | undefined
  return (wire: string, frame: unknown, { op, work }: FrameRoute, release: () => void) => {
    const owner = handlers.owner(ws)
    const arrived = performance.now()
    const run = handlers.telemetry.queued(work, async () => {
      handlers.telemetry.queueWait(performance.now() - arrived, work)
      if (ws.readyState === 1) await handlers.message(ws, req, wire, frame)
      else traceDisconnected(op, owner, frame)
    }, prior?.op)
    const submit = () => handlers.enqueue(work, run)
    const done = (prior ? prior.done.then(submit) : submit()).finally(() => {
      queued.delete(done)
      if (prior?.done === done) prior = undefined
      release()
    })
    prior = { done, op }
    queued.add(done)
  }
}
