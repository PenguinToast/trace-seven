import { english, type Message } from './messageFormat.ts'

// Keep structured diagnostics through rejected RPCs and local import errors.
// English stays available to non-UI callers through the standard Error API.
export class MessageError extends Error {
  readonly detail: Message
  constructor(detail: Message) {
    super(english(detail))
    this.detail = detail
  }
}

// A newer reader may understand this format, position or move. Keep
// transport, permission and size-limit failures out of update recovery.
export class ReplayReadError extends MessageError {}

export function errorMessage(error: unknown) {
  return error instanceof MessageError ? error.detail : error instanceof Error ? error.message : String(error)
}
