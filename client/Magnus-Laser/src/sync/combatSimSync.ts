import { SessionStore, useSession } from '@/state/sessionStore'
import type { GameSnapshot } from '@/types/session'
import { db } from '@/utils/db'
import type {
    Blast,
    BoardMap,
    Initiative,
    Image as MLImage,
    Map as MLMap,
    RollHistoryEntry,
    Token,
    Wall,
} from '@/views/CombatSim/utils/types'

let started = false
let sendTimer: ReturnType<typeof setTimeout> | undefined

export function scheduleSendFullSnapshot() {
    if (sendTimer) clearTimeout(sendTimer)
    sendTimer = setTimeout(async () => {
        try {
            const state = useSession.getState()
            if (state.role !== 'dm') {
                return
            }
            if (!state.connected || !state.session) {
                return
            }
            const full = await buildCombatSimSnapshot()
            state.sendSnapshot(full)
        } catch (err) {
            console.warn('[CombatSimSync] scheduled sendSnapshot failed', err)
        }
    }, 250)
}

async function buildCombatSimSnapshot(): Promise<GameSnapshot> {
    // Read DM tables
    const [boardMaps, tokens, maps, walls, images, blasts, initiative, rollHistory] = await Promise.all([
        db.boardMaps.toArray(),
        db.tokens.toArray(),
        db.maps.toArray(),
        db.walls.toArray(),
        db.images.toArray(),
        db.blasts.toArray(),
        db.initiative.toArray(),
        db.rollHistory.toArray().catch(() => [] as RollHistoryEntry[]),
    ])

    // Include base64 encoded blobs for transport via signaling
    const mapMeta = (await Promise.all(
        maps.map(async (m) => {
            const { id, name, mimeType, width, height, gridSize, snapToGrid, gridColorHex, gridAlpha, size, hash } =
                m as MLMap
            let blobBase64: string | undefined
            const mapWithBlob = m as MLMap & { blob?: Blob }
            if (mapWithBlob.blob) {
                try {
                    const arrayBuf = await mapWithBlob.blob.arrayBuffer()
                    const bytes = new Uint8Array(arrayBuf)
                    let binary = ''
                    for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i])
                    blobBase64 = globalThis.btoa(binary)
                } catch (error) {
                    console.warn('[CombatSimSync] Failed to encode map blob:', error)
                }
            }
            return {
                id,
                name,
                mimeType,
                width,
                height,
                gridSize,
                snapToGrid,
                gridColorHex,
                gridAlpha,
                size,
                hash,
                blobBase64,
            } as Partial<MLMap> & { blobBase64?: string }
        })
    )) as unknown as MLMap[]

    const imageMeta = (await Promise.all(
        images.map(async (im) => {
            const { id, name, mimeType, width, height, size, hash } = im as MLImage
            let blobBase64: string | undefined
            const imageWithBlob = im as MLImage & { blob?: Blob }
            if (imageWithBlob.blob) {
                try {
                    const arrayBuf = await imageWithBlob.blob.arrayBuffer()
                    const bytes = new Uint8Array(arrayBuf)
                    let binary = ''
                    for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i])
                    blobBase64 = globalThis.btoa(binary)
                } catch (error) {
                    console.warn('[CombatSimSync] Failed to encode image blob:', error)
                }
            }
            return {
                id,
                name,
                mimeType,
                width,
                height,
                size,
                hash,
                blobBase64,
            } as Partial<MLImage> & { blobBase64?: string }
        })
    )) as unknown as MLImage[]

    const snapshot: GameSnapshot = {
        version: useSession.getState().snapshot.version ?? 0,
        custom: {
            combatSim: {
                boardMaps: boardMaps as BoardMap[],
                tokens: tokens as Token[],
                maps: mapMeta,
                walls: walls as Wall[],
                images: imageMeta,
                blasts: blasts as Blast[],
                // extended v1.1
                initiative: initiative,
                rollHistory: rollHistory ?? [],
            },
        },
    }
    return snapshot
}

async function applyCombatSimSnapshot(snap: GameSnapshot) {
    // Only players should apply snapshots
    const state = useSession.getState()
    if (state.role !== 'player') {
        return
    }

    type CombatSimPayload = {
        boardMaps: BoardMap[]
        tokens: Token[]
        maps: MLMap[]
        walls: Wall[]
        images: MLImage[]
        blasts: Blast[]
        initiative?: Initiative[]
        rollHistory?: RollHistoryEntry[]
    }
    const cs = snap.custom?.combatSim as CombatSimPayload | undefined
    if (!cs) {
        return
    }

    await db.transaction(
        'rw',
        [
            db.sessionBoardMaps,
            db.sessionTokens,
            db.sessionMaps,
            db.sessionWalls,
            db.sessionImages,
            db.sessionBlasts,
            db.sessionInitiative,
            db.sessionRollHistory,
        ],
        async () => {
            await Promise.all([
                db.sessionBoardMaps.clear(),
                db.sessionTokens.clear(),
                db.sessionMaps.clear(),
                db.sessionWalls.clear(),
                db.sessionImages.clear(),
                db.sessionBlasts.clear(),
                db.sessionInitiative.clear(),
                db.sessionRollHistory.clear(),
            ])
            await Promise.all([
                db.sessionBoardMaps.bulkPut(cs?.boardMaps ?? []),
                db.sessionTokens.bulkPut(cs?.tokens ?? []),
                db.sessionMaps.bulkPut(
                    await Promise.all(
                        ((cs?.maps ?? []) as (MLMap & { blobBase64?: string })[]).map(async (m) => {
                            const result = { ...m, blob: undefined } as unknown as MLMap
                            // Ensure blob field is either a valid Blob or undefined
                            if (m.blobBase64) {
                                try {
                                    const binary = globalThis.atob(m.blobBase64)
                                    const bytes = new Uint8Array(binary.length)
                                    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
                                    result.blob = new Blob([bytes], { type: m.mimeType })
                                } catch (error) {
                                    console.warn('[CombatSimSync] Failed to decode map blob:', error)
                                }
                            }
                            return result
                        })
                    )
                ),
                db.sessionWalls.bulkPut(cs?.walls ?? []),
                db.sessionImages.bulkPut(
                    await Promise.all(
                        ((cs?.images ?? []) as (MLImage & { blobBase64?: string })[]).map(async (im) => {
                            const result = { ...im, blob: undefined } as unknown as MLImage
                            // Ensure blob field is either a valid Blob or undefined
                            if (im.blobBase64) {
                                try {
                                    const binary = globalThis.atob(im.blobBase64)
                                    const bytes = new Uint8Array(binary.length)
                                    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i)
                                    result.blob = new Blob([bytes], { type: im.mimeType })
                                } catch (error) {
                                    console.warn('[CombatSimSync] Failed to decode image blob:', error)
                                }
                            }
                            return result
                        })
                    )
                ),
                db.sessionBlasts.bulkPut(cs?.blasts ?? []),
                db.sessionInitiative.bulkPut(cs?.initiative ?? []),
                db.sessionRollHistory.bulkPut(cs?.rollHistory ?? []),
            ])
        }
    )

    // Player: request missing assets (maps/images) over WebRTC datachannel
    try {
        const state = useSession.getState()
        if (state.role !== 'player') {
            return
        }
        const requested: Array<{ type: 'map' | 'image'; id: string; hash: string }> = []

        // Maps
        const maps: MLMap[] = (cs?.maps ?? []) as MLMap[]
        for (const m of maps) {
            if (!m?.id) continue
            const row = (await db.sessionMaps.get(m.id)) as unknown as { blob?: Blob } | undefined
            const blob: Blob | undefined = row?.blob
            const expectedSize = m.size
            const expectedHash = m.hash
            if (!blob || (typeof expectedSize === 'number' && blob.size !== expectedSize)) {
                requested.push({ type: 'map', id: m.id, hash: expectedHash ?? '' })
            }
        }

        // Images
        const images: MLImage[] = (cs?.images ?? []) as MLImage[]
        for (const im of images) {
            if (!im?.id) continue
            const row = (await db.sessionImages.get(im.id)) as unknown as { blob?: Blob } | undefined
            const blob: Blob | undefined = row?.blob
            const expectedSize = im.size
            const expectedHash = im.hash
            if (!blob || (typeof expectedSize === 'number' && blob.size !== expectedSize)) {
                requested.push({ type: 'image', id: im.id, hash: expectedHash ?? '' })
            }
        }

        if (requested.length > 0) {
            state.sendAction({ kind: 'ASSET_REQUEST', assets: requested })
        }
    } catch (err) {
        console.warn('Failed to request missing assets', err)
    }
}

export function initCombatSimSync() {
    if (started) return
    started = true

    // When snapshot changes, players mirror combat sim data into session tables
    const unsubSnapshot = useSession.subscribe((state, prev) => {
        if (state.role !== 'player') {
            return
        }
        if (state.snapshot === prev.snapshot) {
            return
        }
        applyCombatSimSnapshot(state.snapshot).catch((err) =>
            console.warn('[CombatSimSync] applyCombatSimSnapshot failed', err)
        )
    })

    const unsubPeers = useSession.subscribe((state, prev) => {
        if (state.role !== 'dm' || state.peers === prev.peers) return
        const seen = new Set(prev.peers.map((peer) => peer.id))
        if (state.peers.some((peer) => peer.role === 'player' && !seen.has(peer.id))) {
            scheduleSendFullSnapshot()
        }
    })

    // The host role may be selected long after the application has mounted.
    const onChange = () => {
        const { role, connected, session } = useSession.getState()
        if (role === 'dm' && connected && session) scheduleSendFullSnapshot()
    }
    const tables = [db.tokens, db.walls, db.blasts, db.boardMaps, db.maps, db.images, db.initiative, db.rollHistory]
    for (const table of tables) {
        table.hook('creating', onChange)
        table.hook('updating', onChange)
        table.hook('deleting', onChange)
    }
    return () => {
        if (sendTimer) clearTimeout(sendTimer)
        unsubSnapshot()
        unsubPeers()
        for (const table of tables) {
            table.hook('creating').unsubscribe(onChange)
            table.hook('updating').unsubscribe(onChange)
            table.hook('deleting').unsubscribe(onChange)
        }
        started = false
    }
}

// Helper function to send mutations for real-time sync

export const sendMutation = (
    table: string,
    op: 'insert' | 'update' | 'delete',
    record: Record<string, unknown>,
    useSessionTables: () => boolean,
    session: SessionStore
) => {
    if (!useSessionTables() || !session.connected) {
        return // Only players in sessions with WebRTC connection can send mutations
    }

    session.sendAction({
        kind: 'COMBAT_SIM_MUTATION',
        ops: [{ table, op, record }],
        ts: Date.now(),
    })
}
