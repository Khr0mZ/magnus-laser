import { afterEach, describe, expect, it, vi } from 'vitest'
import { db } from './db'
import { exportPreferences } from './preferenceBackup'
import { loadPreferences, restoreBackup, savePreferences } from './storage'

afterEach(async () => {
    vi.restoreAllMocks()
    await db.delete()
    await db.open()
})

describe('campaign backups', () => {
    it('never exports provider keys or replaces local keys from legacy backups', async () => {
        const credentials = { openAIApiKey: 'local-a', geminiApiKey: 'local-b', huggingFaceApiKey: 'local-c' }
        await savePreferences({ ...(await loadPreferences()), ...credentials })
        const prefs = exportPreferences(await loadPreferences())
        for (const key of Object.keys(credentials)) expect(prefs).not.toHaveProperty(key)
        await restoreBackup({
            preferences: { ...prefs, language: 'es', readerMode: true, openAIApiKey: 'from-file', geminiApiKey: '' },
        })
        expect(await loadPreferences()).toMatchObject({ ...credentials, language: 'es', readerMode: true })
    })

    it('rejects external assets without fetching them and rolls back earlier writes', async () => {
        await restoreBackup({ combatSimTokens: [{ id: 'existing' }] })
        const fetch = vi.spyOn(globalThis, 'fetch').mockRejectedValue(new Error('unexpected network'))
        await expect(restoreBackup({
            combatSimTokens: [{ id: 'new' }],
            combatSimImages: [{ id: 'bad', blobData: 'https://example.com/image' }],
        })).rejects.toThrow('embedded asset')
        expect(fetch).not.toHaveBeenCalled()
        expect(await db.tokens.toArray()).toEqual([{ id: 'existing' }])
    })

    it('rolls back changes when a nested collection fails validation in IndexedDB', async () => {
        await expect(restoreBackup({
            preferences: { language: 'es' },
            mapMarkers: [{ buildingId: 'missing-id' }],
        })).rejects.toThrow()
        expect((await loadPreferences()).language).toBe('en')
    })

    it('restores embedded images and rejects malformed collections', async () => {
        const backup = { combatSimImages: [{ id: 'one', name: 'one', blobData: 'data:image/png;base64,YQ==' }] }
        await expect(restoreBackup(backup)).resolves.toEqual({ importedCollections: 1, importedRegistries: 1 })
        expect(await db.images.count()).toBe(1)
        await expect(restoreBackup({ combatSimImages: 'invalid' })).rejects.toThrow('Invalid collection')
        expect(await db.images.count()).toBe(1)
    })
})
