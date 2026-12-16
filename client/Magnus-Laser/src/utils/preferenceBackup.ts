import type { AppPreferences } from './db'

// Only portable display settings belong in a campaign backup.
export function exportPreferences(prefs: AppPreferences) {
    const { viewPreferences, readerMode, animationsEnabled, loaderEnabled, language } = prefs
    return { viewPreferences, readerMode, animationsEnabled, loaderEnabled, language }
}

export function importPreferences(value: unknown, current: AppPreferences): AppPreferences {
    if (!value || typeof value !== 'object' || Array.isArray(value)) throw new Error('Invalid preferences')
    const prefs = value as Record<string, unknown>
    const next = { ...current }
    for (const key of ['readerMode', 'animationsEnabled', 'loaderEnabled'] as const) {
        if (typeof prefs[key] === 'boolean') next[key] = prefs[key]
    }
    if (typeof prefs.language === 'string' && /^(en|es)(-[a-z]{2})?$/i.test(prefs.language)) {
        next.language = prefs.language
    }
    if (prefs.viewPreferences && typeof prefs.viewPreferences === 'object' && !Array.isArray(prefs.viewPreferences)) {
        next.viewPreferences = Object.fromEntries(
            Object.entries(prefs.viewPreferences).filter(([, enabled]) => typeof enabled === 'boolean')
        )
    }
    return next
}
