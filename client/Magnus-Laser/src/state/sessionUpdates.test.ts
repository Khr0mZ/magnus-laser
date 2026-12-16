import { describe, expect, it } from 'vitest'
import { applySessionUpdate } from './sessionUpdates'

describe('session updates', () => {
    const record = { id: 'a', owner: 'Sam', stats: { health: 20, actions: [{ value: 1 }] } }

    it('merges nested updates and addresses existing array items without mutating the source', () => {
        expect(applySessionUpdate(record, { stats: { health: 19 }, 'stats.actions.0.value': 2 }))
            .toEqual({ ...record, stats: { health: 19, actions: [{ value: 2 }] } })
        expect(record.stats.actions[0].value).toBe(1)
    })

    it.each(['owner', 'mapId', 'id', 'stats.__proto__.value', 'constructor.prototype.value',
        'stats.actions.9000000', 'stats.actions.length', 'stats..value'])('rejects %s', (key) => {
        expect(applySessionUpdate(record, { [key]: 1 })).toBeNull()
    })
})
