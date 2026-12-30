import type { ReactNode } from 'react'
import type { Snapshot } from '../api'
import { SESSION_KIND } from '../format'
import { amount } from '../units'

interface Props {
  snapshot: Snapshot
  onSetups: () => void
  /** Affiché à droite. */
  children?: ReactNode
}

const FACT = 'flex min-w-0 flex-col border-r border-line px-4 py-1.5 text-left leading-[1.35]'

export function ContextBar({ snapshot: { session, setup, live }, onSetups, children }: Props) {
  return (
    <div className="flex min-h-12.5 shrink-0 flex-wrap border-b border-line bg-panel">
      {session ? (
        <>
          <Fact label="Voiture" value={session.car_name} />
          <Fact label="Circuit" value={session.track_name} />
          <Fact label="Séance" value={SESSION_KIND[session.kind]} />
          <button className={`${FACT} hover:bg-hover`} title="Changer de setup" onClick={onSetups}>
            <Text label="Setup actif" value={setup ?? 'non choisi'} />
          </button>
          {live && <Fact label="Piste" value={amount('temp', live.road_temp)} />}
        </>
      ) : (
        <span className="self-center px-4 text-muted">Aucune séance</span>
      )}
      <div className="ml-auto flex items-center px-4">{children}</div>
    </div>
  )
}

const Text = ({ label, value }: { label: string; value: string }) => (
  <>
    <span className="text-sm text-muted">{label}</span>
    <b>{value}</b>
  </>
)

const Fact = (props: { label: string; value: string }) => (
  <span className={FACT}>
    <Text {...props} />
  </span>
)
