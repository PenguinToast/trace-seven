import { AwsClient } from 'aws4fetch'
import { bugTextLimit } from '../../protocol.ts'
import { plain } from '../validation.ts'
import { emailAddress } from './input.ts'

const subject = 'Your Trace Seven account'
const sesRegion = 'us-west-2'
const sesEndpoint = 'https://email.us-west-2.amazonaws.com/v2/email/outbound-emails'

type ResendMessage = { from: string; to: string[]; subject: string; text: string; reply_to?: string }

function postResend(send: typeof fetch, key: string, message: ResendMessage, idempotencyKey?: string) {
  const headers: Record<string, string> = { Authorization: 'Bearer ' + key, 'Content-Type': 'application/json' }
  if (idempotencyKey) headers['Idempotency-Key'] = idempotencyKey
  return send('https://api.resend.com/emails', {
    method: 'POST', redirect: 'error', signal: AbortSignal.timeout(8000), headers, body: JSON.stringify(message),
  })
}

export function accountMailTransport(env: NodeJS.ProcessEnv, send: typeof fetch = fetch) {
  const { EMAIL_PROVIDER: provider, EMAIL_FROM: from } = env
  if ((provider ?? 'resend') === 'resend') {
    const key = env.RESEND_API_KEY
    if (provider === undefined && !key && !from) return undefined
    if (!key || !from) throw Error('Configure RESEND_API_KEY and EMAIL_FROM together.')
    return async (email: string, text: string) => {
      const response = await postResend(send, key, { from, to: [email], subject, text })
      await response.body?.cancel()
      if (!response.ok) throw Error('Resend did not accept the message.')
    }
  }
  if (provider !== 'ses') throw Error('Unsupported EMAIL_PROVIDER.')
  const { SES_ACCESS_KEY_ID: accessKeyId, SES_SECRET_ACCESS_KEY: secretAccessKey,
    SES_SESSION_TOKEN: sessionToken, SES_CONFIGURATION_SET: configSet } = env
  if (env.SES_REGION !== sesRegion || !accessKeyId || !secretAccessKey || !from)
    throw Error('SES requires SES_REGION=us-west-2, SES_ACCESS_KEY_ID, SES_SECRET_ACCESS_KEY and EMAIL_FROM.')
  if (configSet !== undefined && !/^[a-zA-Z0-9_-]{1,64}$/.test(configSet)) throw Error('Invalid SES_CONFIGURATION_SET.')
  const signer = new AwsClient({ accessKeyId, secretAccessKey, sessionToken, region: sesRegion, service: 'ses' })
  return async (email: string, text: string) => {
    // A lost response can mean SES already accepted the message. Send just once.
    const request = await signer.sign(sesEndpoint, {
      method: 'POST', redirect: 'error', signal: AbortSignal.timeout(8000), aws: { allHeaders: true },
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ FromEmailAddress: from, Destination: { ToAddresses: [email] },
        Content: { Simple: { Subject: { Data: subject, Charset: 'UTF-8' }, Body: { Text: { Data: text, Charset: 'UTF-8' } } } },
        ConfigurationSetName: configSet }),
    })
    const response = await send(request)
    if (!response.ok) {
      await response.body?.cancel()
      throw Error('SES did not accept the message.')
    }
    const receipt = await response.json()
    if (typeof receipt?.MessageId !== 'string' || !receipt.MessageId) throw Error('SES did not return a message ID.')
  }
}

export type BugReportMail = { id: string; description: string; replyTo?: string }
export class ReportMailRejected extends Error {}
export const definitelyRejectedReport = (error: unknown) => error instanceof ReportMailRejected

export function bugReportMailTransport(env: NodeJS.ProcessEnv, send: typeof fetch = fetch) {
  const { BUG_REPORT_EMAIL: support, EMAIL_FROM: from, RESEND_API_KEY: key } = env
  if (!support) return undefined
  if (support !== 'support@traceseven.net') throw Error('BUG_REPORT_EMAIL must be support@traceseven.net when set.')
  if ((env.EMAIL_PROVIDER ?? 'resend') !== 'resend' || !key || !/^[A-Za-z0-9_.~+/-]+=*$/.test(key) ||
      !from || !plain(from, 320)) throw Error('Bug report email requires a Resend sender and API key.')
  // Resend accepts a bare mailbox or a display name followed by <mailbox>.
  const sender = /^[^<>]+ <([^<>]+)>$/.exec(from)?.[1] ?? from
  emailAddress(sender)

  return async ({ id, description, replyTo }: BugReportMail) => {
    if (!/^TS-[A-F0-9]{16}$/.test(id) || !plain(description, bugTextLimit, true) || !description.trim())
      throw new ReportMailRejected('Invalid bug report notification.')
    let replyAddress: string | undefined
    if (replyTo !== undefined) {
      try { replyAddress = emailAddress(replyTo) } catch { throw new ReportMailRejected('Invalid bug report reply address.') }
    }
    const text = replyAddress ? description : description + '\n\nThis report has no contact email.'
    const message = { from, to: [support], subject: 'Trace Seven bug report ' + id, text, reply_to: replyAddress }
    let response: Response
    try {
      response = await postResend(send, key, message, 'bug-report/' + id)
    } catch {
      throw Error('Resend did not confirm bug report delivery.')
    }
    if (!response.ok) {
      await response.body?.cancel().catch(() => {})
      // Conflict can mean a concurrent or earlier request used this same key.
      // Neither conflicts nor server/transport errors establish that no mail was sent.
      if ([400, 401, 403, 404, 422, 429].includes(response.status))
        throw new ReportMailRejected(`Resend rejected the bug report (HTTP ${response.status}).`)
      throw Error(`Resend did not confirm bug report delivery (HTTP ${response.status}).`)
    }
    const receipt = await response.json().catch(() => null)
    if (typeof receipt?.id !== 'string' || !receipt.id) throw Error('Resend did not return a bug report message ID.')
  }
}
