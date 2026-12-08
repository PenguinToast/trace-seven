import { msg, type Message } from '../engine/messages.ts'

// These outcomes belong to the raid itself. No card is in focus.
export const raidChoices: Record<string, Message> = {
  sell: msg('Audit sold'), publish: msg('Audit published'), extract: msg('Take the safe exit'),
  theft: msg('Steal'), push: msg('Continue'),
}
