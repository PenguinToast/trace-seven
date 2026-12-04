import assert from 'node:assert/strict'
import test from 'node:test'
import type { RoomInfo } from '../../protocol.ts'
import { chatReadKey, passRoomRead, roomReadKey, roomUnread } from '../../ui/chatRead.ts'
import { tab } from '../../ui/storage.ts'

const room: RoomInfo = {
  id: 'room', side: 'corp', title: 'Testing', private: true, format: 'standard', seats: {},
  chatId: 'pair',
  chat: [
    { n: 7, at: 7, name: 'Iara', side: 'runner', text: 'Hello' },
    { n: 8, at: 8, name: 'Celia', side: 'corp', text: 'Hi', mine: true },
    { n: 9, at: 9, name: 'Luz', text: 'Ready?' },
  ],
}

test('a deal carries only the messages already read by this seat into table chat', () => {
  tab.set(roomReadKey(room), '7')
  passRoomRead([room], [{ ...room }])
  assert.equal(roomUnread(room), 1)
  passRoomRead([room], [{ ...room, match: 'game', chat: undefined }])
  assert.equal(tab.get(chatReadKey('game', 'corp')), '7')
  assert.equal(tab.get(chatReadKey('game', 'runner')), null)
  assert.equal(tab.get(roomReadKey(room)), null)
})

test('a replacement opponent, switched seat, spectator or new room cannot inherit a read marker', () => {
  const next = { ...room, match: 'other', chat: undefined }
  for (const changed of [{ chatId: 'rematch' }, { side: 'runner' }, { side: undefined }, { id: 'new' }] as const) {
    tab.set(roomReadKey(room), '9')
    passRoomRead([room], [{ ...next, ...changed }])
    assert.equal(tab.get(roomReadKey(room)), null)
    assert.equal(tab.get(chatReadKey('other', 'corp')), null)
    assert.equal(tab.get(chatReadKey('other', 'runner')), null)
  }
})
