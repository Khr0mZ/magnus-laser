const reserved = new Set(['__proto__', 'prototype', 'constructor'])

// Network changes can use nested objects or Dexie-style dotted paths.
// Only descend through own fields and existing array elements.
export function applySessionUpdate<T extends object>(record: T, changes: Record<string, unknown>): T | null {
    const next = structuredClone(record)
    function assign(target: object, path: string[], value: unknown, depth: number): boolean {
        const [key, ...rest] = path
        if (!key || reserved.has(key) || depth > 16) return false
        if (depth === 0 && ['id', 'owner', 'mapId'].includes(key)) return false
        if (Array.isArray(target) && (!/^(0|[1-9]\d*)$/.test(key) || Number(key) >= target.length)) return false

        const obj = target as Record<string, unknown>
        if (rest.length || (value && typeof value === 'object' && !Array.isArray(value))) {
            if (!Object.prototype.hasOwnProperty.call(obj, key)) obj[key] = {}
            const child = obj[key]
            if (!child || typeof child !== 'object') return false
            if (rest.length) return assign(child, rest, value, depth + 1)
            return Object.entries(value as object).every(([name, v]) => assign(child, name.split('.'), v, depth + 1))
        }
        obj[key] = value
        return true
    }

    return Object.entries(changes).every(([name, value]) => assign(next, name.split('.'), value, 0)) ? next : null
}
