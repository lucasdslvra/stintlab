import { useEffect, useState } from 'react'
import { api, type PitPlan } from '../api'

/** Les arrêts que l'assistant vocal rappelle pendant la course. */
export function Announced({ next }: { next: PitPlan }) {
  const [kept, setKept] = useState<PitPlan | null>(null)
  const [error, setError] = useState('')
  useEffect(() => {
    api.racePlan().then(setKept, () => {})
  }, [])
  const keep = (plan: PitPlan | null) =>
    api.setRacePlan(plan).then(
      () => {
        setKept(plan)
        setError('')
      },
      (e) => setError(String(e)),
    )

  const laps = kept?.stops.map((s) => s.after) ?? []
  const same = JSON.stringify(kept) === JSON.stringify(next)
  if (laps.length === 0 && next.stops.length === 0) return null
  return (
    <div className="mt-3 flex flex-col gap-2">
      {laps.length > 0 && (
        <p>
          L’assistant vocal annonce {laps.length > 1 ? 'tes arrêts après les tours' : 'ton arrêt après le tour'}{' '}
          {new Intl.ListFormat('fr').format(laps.map(String))}.
        </p>
      )}
      {next.stops.length > 0 && (
        <p className="hint">
          {next.stops.some((s) => s.tyres) && next.wear_ms > 0
            ? 'Avec le module du jeu, il dit aussi si un undercut ou un overcut est possible.'
            : 'Pour qu’il juge aussi l’undercut et l’overcut, il faut l’usure et un arrêt avec des pneus neufs.'}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {next.stops.length > 0 && !same && (
          <button className="btn-outline" onClick={() => keep(next)}>
            Annoncer ces arrêts en course
          </button>
        )}
        {laps.length > 0 && (
          <button className="btn-outline" onClick={() => keep(null)}>
            Ne plus les annoncer
          </button>
        )}
      </div>
      {error && <p role="alert">{error}</p>}
    </div>
  )
}
