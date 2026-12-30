import { getVersion } from '@tauri-apps/api/app'
import { useEffect, useState } from 'react'
import type { Connection, Snapshot } from '../api'

const CONNECTION: Record<Connection, string> = {
  waiting: 'En attente d’Assetto Corsa',
  menu: 'Assetto Corsa lancé, pas encore en piste',
  replay: 'Assetto Corsa lancé, replay en cours',
  pause: 'Assetto Corsa en pause',
  live: 'Télémétrie reçue',
}

export function StatusBar({ snapshot: { connection, demo } }: { snapshot: Snapshot }) {
  const [version, setVersion] = useState('')
  useEffect(() => {
    void getVersion().then(setVersion)
  }, [])
  return (
    <footer className="flex shrink-0 border-t border-line bg-chrome text-sm leading-6.5 text-muted">
      <span className="flex items-center gap-2 border-r border-line px-4" role="status">
        <span aria-hidden className={`size-2 rounded-full ${connection === 'live' ? 'bg-good' : 'bg-dim'}`} />
        {CONNECTION[connection]}
      </span>
      {demo && (
        <span className="border-r border-line px-4">
          Démonstration : voiture, circuit et chronos inventés, rien n’est enregistré
        </span>
      )}
      <span className="ml-auto px-4">StintLab {version}</span>
    </footer>
  )
}
