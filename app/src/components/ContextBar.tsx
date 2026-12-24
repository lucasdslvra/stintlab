import type { ReactNode } from 'react'
import type { Connection, Snapshot } from '../api'
import { SESSION_KIND } from '../format'

const CONNECTION: Record<Connection, string> = {
  waiting: 'En attente d’Assetto Corsa',
  menu: 'AC lancé, pas encore en piste',
  replay: 'AC lancé, replay en cours',
  pause: 'AC en pause',
  live: 'AC lancé, télémétrie reçue',
}

interface Props {
  snapshot: Snapshot
  onSetups: () => void
  /** Affiché juste avant l'état du jeu. */
  children?: ReactNode
}

export function ContextBar({ snapshot, onSetups, children }: Props) {
  const { session, setup, connection, demo } = snapshot
  const live = connection === 'live'
  return (
    <div className="flex min-h-14 shrink-0 flex-wrap items-center gap-x-6 gap-y-1.5 bg-mist px-8 py-1.5 text-[15px]">
      {session ? (
        <>
          <Fact label="Voiture" value={session.car_name} />
          <Fact label="Circuit" value={session.track_name} />
          <Fact label="Séance" value={SESSION_KIND[session.kind]} />
          <button className="underline-offset-3 hover:underline" title="Changer de setup" onClick={onSetups}>
            <Fact label="Setup" value={setup ?? 'non choisi'} />
          </button>
        </>
      ) : (
        <span className="text-muted">Aucune séance</span>
      )}
      <div className="ml-auto flex items-center gap-4">
        {children}
        <span className="inline-flex items-center gap-2" role="status">
          <span
            aria-hidden
            className={`size-3 rounded-full ${live ? 'bg-link' : 'ring-2 ring-ink ring-inset'}`}
          />
          {demo ? 'Démonstration, rien n’est enregistré' : CONNECTION[connection]}
        </span>
      </div>
    </div>
  )
}

function Fact({ label, value }: { label: string; value: string }) {
  return (
    <span>
      <span className="text-muted">{label}</span> <b className="font-semibold">{value}</b>
    </span>
  )
}
