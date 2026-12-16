import { afterEach, expect, it, vi } from 'vitest'
import { SignalingClient } from './signaling'

const sockets: FakeSocket[] = []

class FakeSocket extends globalThis.EventTarget {
    static OPEN = 1
    readyState = FakeSocket.OPEN
    sent: string[] = []
    constructor() {
        super()
        sockets.push(this)
    }
    send(text: string) {
        this.sent.push(JSON.parse(text).t)
    }
    close() {
        this.readyState = 3
        this.dispatchEvent(new globalThis.CloseEvent('close', { code: 1006 }))
    }
}

afterEach(() => {
    sockets.length = 0
    vi.unstubAllGlobals()
    vi.useRealTimers()
})

it('rejoins before forwarding queued player messages and stops retrying after leaving', async () => {
    vi.stubGlobal('WebSocket', FakeSocket)
    vi.useFakeTimers()
    const client = new SignalingClient('https://example.test')
    const connected = client.connect({ role: 'player', name: 'Lee' })
    sockets[0].dispatchEvent(new Event('open'))
    await connected
    client.send({ t: 'JOIN_SESSION', code: 'local', name: 'Lee' })
    sockets[0].close()
    client.send({ t: 'ACTION', actor: 'lee', action: {}, id: 'a' })
    await vi.advanceTimersByTimeAsync(3000)
    sockets[1].dispatchEvent(new Event('open'))
    await client.ensureOpen()
    expect(sockets[1].sent).toEqual(['HELLO', 'JOIN_SESSION', 'ACTION'])
    client.close()
    await vi.advanceTimersByTimeAsync(30_000)
    expect(sockets).toHaveLength(2)
})
