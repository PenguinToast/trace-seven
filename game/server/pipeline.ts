import type { Client } from 'pg'

// Only group statements safe to submit before the first result is known.
// PostgreSQL still executes them in order on this connection. In READ
// COMMITTED a read following a contended lock gets a fresh snapshot.
export async function pipeline<A, B>(db: Client, first: Promise<A>, next: () => Promise<B>): Promise<[A, B]> {
  if (!db.pipeline) return [await first, await next()]
  // Drain both before rollback or reuse. Preserve the original error even
  // when the following statement fails because the transaction aborted.
  const [a, b] = await Promise.allSettled([first, Promise.resolve().then(next)])
  if (a.status === 'rejected') throw a.reason
  if (b.status === 'rejected') throw b.reason
  return [a.value, b.value]
}
