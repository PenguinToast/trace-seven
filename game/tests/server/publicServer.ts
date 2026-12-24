import type { TestContext } from 'node:test'
import assert from 'node:assert/strict'
import { once } from 'node:events'
import { request } from 'node:http'
import { initializeDatabase } from '../../server/initialize.ts'
import { localServer, testDB } from './testServer.ts'

export const publicOrigin = 'https://game.example.org'
export async function accountNodes(t: TestContext, config: Record<string, string> = {}) {
  const database = await testDB(t)
  await initializeDatabase(database.db, (await database.db.query('SELECT current_user AS role')).rows[0].role)
  const env = { ...config, GAME_MULTI_ACTIVE: '1', PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1' }
  const [left, right] = await Promise.all([localServer(t, env, database), localServer(t, env, database)])
  return { db: database.db, a: proxy(left.url), b: proxy(right.url), left, right }
}

export function proxy(url: () => string, origin = publicOrigin, upload: 'normal' | 'headers' | 'chunked' = 'normal') {
  return async (op: string, data?: object, cookie = '', address = '192.0.2.1') => {
    const req = request(url() + '/api/' + op, {
      method: data ? 'POST' : 'GET',
      headers: {
        Host: new URL(origin).host,
        Origin: origin,
        'X-Forwarded-Proto': 'https',
        'X-Real-IP': address,
        'Content-Type': 'application/json',
        Cookie: cookie,
      },
    })
    const body = data && JSON.stringify(data)
    if (body && upload === 'headers') {
      req.setHeader('Content-Length', Buffer.byteLength(body))
      req.end()
    } else if (body && upload === 'chunked') {
      req.write(body)
      req.end()
    } else req.end(body)
    const [response] = await once(req, 'response')
    const chunks: Buffer[] = []
    for await (const part of response) chunks.push(part)
    const cookies: string[] = response.headers['set-cookie'] ?? []
    const session = cookies.find(value => value.startsWith('__Host-netrunner=')) ?? ''
    const guest = cookies.find(value => value.startsWith('__Host-trace7-guest=')) ?? ''
    for (const value of [session, guest].filter(Boolean)) {
      assert.match(value, /; Secure/i)
      assert.match(value, /; HttpOnly/i)
      assert.match(value, /; SameSite=Strict/i)
      assert.match(value, /; Path=\//i)
    }
    return {
      status: response.statusCode,
      value: JSON.parse(Buffer.concat(chunks).toString()),
      setCookie: session,
      cookie: session.split(';')[0],
      guestCookie: guest.split(';')[0],
    }
  }
}
