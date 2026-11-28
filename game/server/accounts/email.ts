import type pg from 'pg'
import { digest, secret } from './credentials.ts'
import { AccountError } from './input.ts'

export function emailAddress(input: unknown) {
  if (typeof input !== 'string') throw new AccountError(400, 'Enter a valid email address.')
  const email = input.trim().toLowerCase()
  const parts = email.split('@')
  if (parts.length !== 2 || email.length > 254 || parts[0].length > 64 ||
      !/^[a-z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[a-z0-9!#$%&'*+/=?^_`{|}~-]+)*$/.test(parts[0]) ||
      !/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/.test(parts[1]))
    throw new AccountError(400, 'Enter a valid email address.')
  return email
}

type Purpose = 'verify' | 'link-email' | 'google-email'
export type EmailProof = { email: string; purpose: Purpose; owner: string | null; google_subject: string | null }

export async function createEmailProof(db: pg.Client, proof: EmailProof) {
  // Only the verified link holder chooses the password and display name.
  const token = secret()
  await db.query('DELETE FROM email_verifications WHERE expires <= now()')
  await db.query(`INSERT INTO email_verifications(token,email,purpose,owner,google_subject,expires)
    VALUES ($1,$2,$3,$4,$5,now()+interval '30 minutes')`,
  [digest(token), proof.email, proof.purpose, proof.owner, proof.google_subject])
  return token
}

export async function readEmailProof(db: pg.Client, token: unknown, purpose: Purpose, consume = false) {
  if (typeof token !== 'string' || !/^[\w-]{43}$/.test(token))
    throw new AccountError(400, 'Use the verification link sent to your email address.')
  const filter = 'WHERE token=$1 AND purpose=$2 AND expires>clock_timestamp()'
  const query = consume ? 'DELETE FROM email_verifications ' + filter + ' RETURNING *'
    : 'SELECT * FROM email_verifications ' + filter
  const proof = (await db.query<EmailProof>(query, [digest(token), purpose])).rows[0]
  if (!proof) throw new AccountError(400, 'This verification link has expired or was already used. Request another.')
  return proof
}

const key = process.env.RESEND_API_KEY
const from = process.env.EMAIL_FROM
if (Boolean(key) !== Boolean(from)) throw Error('Configure RESEND_API_KEY and EMAIL_FROM together.')
export const emailVerification = !!key

export async function sendVerification(email: string, origin: string, delivery: { purpose: Purpose; token: string } | { purpose: 'existing' }) {
  if (!key || !from) throw new AccountError(503, 'Email verification is unavailable on this server.')
  const action = delivery.purpose === 'link-email' ? 'add this address to your existing account'
    : delivery.purpose === 'google-email' ? 'continue signing in with Google' : 'finish creating your account'
  const text = delivery.purpose === 'existing'
    ? `This email address already belongs to a Trace Seven account. To sign in, visit ${origin}/.`
    : `To ${action}, open this link within 30 minutes.\n\n${origin}/#${delivery.purpose}=${delivery.token}`
  try {
    const response = await fetch('https://api.resend.com/emails', {
      method: 'POST', redirect: 'error', signal: AbortSignal.timeout(8000),
      headers: { Authorization: 'Bearer ' + key, 'Content-Type': 'application/json' },
      body: JSON.stringify({ from, to: [email], subject: 'Your Trace Seven account',
        text: text + '\n\nIf you did not request this message, you can ignore it.' }),
    })
    await response.body?.cancel()
    if (!response.ok) throw Error()
  } catch {
    throw new AccountError(503, 'Unable to send the verification email. Try again shortly.')
  }
}
