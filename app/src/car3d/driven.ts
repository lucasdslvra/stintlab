import { useEffect, useState } from 'react'
import { api, type Snapshot } from '../api'
import type { RealCar } from './kn5'

/** La voiture du jeu, ou pourquoi on montre la voiture générique. */
export type Driven = { car: RealCar } | { car: null; why: 'absent' | 'unreadable' }

/** Fichiers mis bout à bout par `car_model` : longueur du nom, nom, longueur du contenu, contenu. */
export function unpack(buffer: ArrayBuffer): [name: string, data: Uint8Array][] {
  const view = new DataView(buffer)
  const out: [string, Uint8Array][] = []
  let at = 0
  const part = () => {
    const size = view.getUint32(at, true)
    at += 4 + size
    return new Uint8Array(buffer, at - size, size)
  }
  while (at < buffer.byteLength) out.push([new TextDecoder().decode(part()), part()])
  return out
}

async function read(): Promise<Driven> {
  const [model, ...skin] = unpack(await api.carModel())
  if (!model) return { car: null, why: 'absent' }
  const { readKn5 } = await import('./kn5')
  try {
    return { car: readKn5(model[1].slice().buffer, new Map(skin)) }
  } catch {
    // Protégé par son auteur, ou abîmé : on n'essaie pas de passer outre.
    return { car: null, why: 'unreadable' }
  }
}

/** Relire une voiture prend une seconde ou deux : on garde la dernière. */
let kept: { key: string; load: Promise<Driven> } | null = null

/** `null` pendant la lecture. */
export function useDriven({ demo, session, game_found }: Snapshot): Driven | null {
  const key = demo ? 'demo' : `${game_found}/${session ? `${session.car}/${session.skin}` : ''}`
  const [found, setFound] = useState<{ key: string; driven: Driven } | null>(null)
  useEffect(() => {
    let current = true
    if (kept?.key !== key) {
      const load: Promise<Driven> = demo
        ? Promise.resolve({ car: null, why: 'absent' })
        : read().catch(() => ({ car: null, why: 'absent' }))
      kept = { key, load }
    }
    void kept!.load.then((driven) => current && setFound({ key, driven }))
    return () => {
      current = false
    }
  }, [key, demo])
  return found?.key === key ? found.driven : null
}
