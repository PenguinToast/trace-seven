import type { TestContext } from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { request } from 'node:http'
import { initializeDatabase } from '../../server/initialize.ts'
import { localServer, testDB } from './testServer.ts'

export const publicOrigin = 'https://game.example.org'
export async function accountNodes(t: TestContext) {
  const database = await testDB(t)
  await initializeDatabase(database.db, (await database.db.query('SELECT current_user AS role')).rows[0].role)
  const env = { GAME_MULTI_ACTIVE: '1', PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1' }
  const [left, right] = await Promise.all([localServer(t, env, database), localServer(t, env, database)])
  return { db: database.db, a: proxy(left.url), b: proxy(right.url), left, right }
}

export function proxy(url: () => string, assertion?: string) {
  return async (op: string, data?: object, cookie = '', address = '192.0.2.1') => {
    const req = request(url() + '/api/' + op, {
      method: data ? 'POST' : 'GET',
      headers: {
        Host: new URL(publicOrigin).host,
        Origin: publicOrigin,
        'X-Forwarded-Proto': 'https',
        'X-Real-IP': address,
        'Content-Type': 'application/json',
        ...(assertion && { 'Cf-Access-Jwt-Assertion': assertion }),
        Cookie: cookie,
      },
    })
    req.end(data && JSON.stringify(data))
    const [response] = await once(req, 'response')
    const chunks: Buffer[] = []
    for await (const part of response) chunks.push(part)
    const session: string = response.headers['set-cookie']?.[0] ?? ''
    if (session) {
      assert.match(session, /^__Host-netrunner=/)
      assert.match(session, /; Secure/i)
      assert.match(session, /; HttpOnly/i)
      assert.match(session, /; SameSite=Strict/i)
      assert.match(session, /; Path=\//i)
    }
    return {
      status: response.statusCode,
      value: JSON.parse(Buffer.concat(chunks).toString()),
      setCookie: session,
      cookie: session.split(';')[0],
    }
  }
}
