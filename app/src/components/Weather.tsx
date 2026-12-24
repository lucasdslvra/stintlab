import { useState } from 'react'
import type { SetupRef, Trial } from '../api'
import { lapTime } from '../format'
import { sameSetup } from '../setup'
import { forConditions } from '../trials'
import { amount } from '../units'

interface Props {
  /** Du plus récent au plus ancien. */
  trials: Trial[]
  /** Température de la piste en ce moment, en °C. */
  live: number | null
  active: SetupRef | null
  onPick: (setup: SetupRef) => void
}

/** Le meilleur setup connu pour la température de la piste. */
export function Weather({ trials, live, active, onPick }: Props) {
  const [typed, setTyped] = useState<number | null>(null)
  const temp = live ?? typed ?? trials[0]?.road_temp
  if (temp === undefined) return null
  const found = forConditions(trials, temp)
  return (
    <section className="mb-6 border-2 border-ink p-4">
      <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
        <h2 className="text-lg font-extrabold">Setup pour la piste du jour</h2>
        {live !== null ? (
          <span>
            Piste à <b>{amount('temp', live)}</b>
          </span>
        ) : (
          <label className="inline-flex items-center gap-3">
            <input
              type="range"
              min={0}
              max={60}
              step={1}
              value={temp}
              aria-valuetext={amount('temp', temp)}
              onChange={(e) => setTyped(Number(e.target.value))}
              className="w-40 accent-ink"
            />
            <span className="min-w-24">
              Piste à <b className="tabular-nums">{amount('temp', temp)}</b>
            </span>
          </label>
        )}
      </div>
      {found ? (
        <div className="mt-2 flex flex-wrap items-center justify-between gap-3">
          <p>
            <b>{found.setup.name}</b> est ton plus rapide sur une piste semblable : {lapTime(found.ms)} de moyenne à{' '}
            {amount('temp', found.tested)}.
          </p>
          {sameSetup(found.setup, active) ? (
            <span className="tag bg-ink text-white">déjà actif</span>
          ) : (
            <button className="btn-outline" onClick={() => onPick(found.setup)}>
              Voir ce setup
            </button>
          )}
        </div>
      ) : (
        <p className="mt-2">Aucun stint d’au moins trois tours valides sur une piste proche de cette température.</p>
      )}
    </section>
  )
}
