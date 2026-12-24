import { check, type Update } from '@tauri-apps/plugin-updater'
import { useCallback, useEffect, useRef, useState } from 'react'

/** Sans réponse au bout de ce délai, on n'insiste pas, en ms. */
const TIMEOUT_MS = 15_000

export type UpdateState =
  | { step: 'searching' | 'current' | 'failed' }
  | { step: 'ready'; version: string }
  /** `share` va de 0 à 1, `null` si la taille est inconnue. */
  | { step: 'loading'; version: string; share: number | null }
  | { step: 'broken'; version: string }

export interface Updates {
  state: UpdateState
  search: () => Promise<void>
  /** Télécharge, vérifie la signature, installe et relance StintLab. */
  install: () => Promise<void>
}

/** Cherche une nouvelle version à l'ouverture. Rien ne s'installe sans un clic. */
export function useUpdates(): Updates {
  const [state, setState] = useState<UpdateState>({ step: 'searching' })
  const found = useRef<Update | null>(null)

  const search = useCallback(async () => {
    setState({ step: 'searching' })
    try {
      found.current = await check({ timeout: TIMEOUT_MS })
      setState(found.current ? { step: 'ready', version: found.current.version } : { step: 'current' })
    } catch {
      setState({ step: 'failed' })
    }
  }, [])
  useEffect(() => void search(), [search])

  const install = useCallback(async () => {
    const update = found.current
    if (!update) return
    const { version } = update
    let [total, received] = [0, 0]
    setState({ step: 'loading', version, share: null })
    try {
      await update.downloadAndInstall((e) => {
        if (e.event === 'Started') total = e.data.contentLength ?? 0
        if (e.event !== 'Progress') return
        received += e.data.chunkLength
        setState({ step: 'loading', version, share: total > 0 ? Math.min(1, received / total) : null })
      })
    } catch {
      setState({ step: 'broken', version })
    }
  }, [])

  return { state, search, install }
}
