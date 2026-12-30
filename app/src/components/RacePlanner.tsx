import { useEffect, useState } from 'react'
import { api, type PitPlan, type Setting, type StintAnalysis } from '../api'
import { lapTime, num } from '../format'
import { pitStops, strategy, type Strategy } from '../race'
import { atLeast, real } from '../setup'
import { NumberField } from './NumberField'

interface Props {
  stint: StintAnalysis | null
  fuel: Setting | undefined
  onFuel: (values: Record<string, number>) => void
}

/** Essence, arrêts et pneus selon la durée de la course. */
export function RacePlanner({ stint, fuel, onFuel }: Props) {
  const analysis = stint?.analysis
  const laps = analysis?.laps ?? []

  const [timed, setTimed] = useState(true)
  const [duration, setDuration] = useState<number | null>(30)
  const [lap, setLap] = useState(() =>
    laps.length > 0 ? Math.round(laps.reduce((sum, l) => sum + l.time_ms, 0) / laps.length / 100) / 10 : null,
  )
  const [perLap, setPerLap] = useState(() =>
    analysis && analysis.fuel_per_lap > 0 ? Math.round(analysis.fuel_per_lap * 100) / 100 : null,
  )
  const [tank, setTank] = useState(() => stint?.tank || (fuel?.range ? real(fuel, fuel.range.max) : null))
  const [tyreLaps, setTyreLaps] = useState<number | null>(null)
  const [spare, setSpare] = useState<number | null>(1)
  const [stop, setStop] = useState<number | null>(30)

  const plan =
    duration && lap && perLap && tank
      ? strategy({
          length: timed ? { minutes: duration } : { laps: duration },
          lapMs: lap * 1000,
          perLap,
          tank,
          tyreLaps,
          spare: spare ?? 0,
          stopSeconds: stop ?? 0,
        })
      : undefined
  const value = plan && fuel ? atLeast(fuel, plan.relays[0]!.fuel) : null
  return (
    <section>
      <h2 className="h2">Calcul de course</h2>
      <p className="hint my-2.5">
        {analysis
          ? 'Rempli avec ton dernier stint. Tu peux tout changer.'
          : 'Roule un stint avec ce setup pour remplir ces cases, ou entre tes propres valeurs.'}
      </p>
      <div className="segments mb-3" role="group" aria-label="Durée de la course">
        <button aria-pressed={timed} onClick={() => setTimed(true)}>
          Course en minutes
        </button>
        <button aria-pressed={!timed} onClick={() => setTimed(false)}>
          Course en tours
        </button>
      </div>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] items-end gap-3">
        <NumberField label={timed ? 'Durée (min)' : 'Durée (tours)'} value={duration} min={1} max={1500} step={1} onChange={setDuration} />
        <NumberField label="Temps au tour (s)" value={lap} min={1} max={1500} step={0.1} onChange={setLap} />
        <NumberField label="Essence par tour (L)" value={perLap} min={0.01} max={50} step={0.01} onChange={setPerLap} />
        <NumberField label="Réservoir (L)" value={tank} min={1} max={500} step={1} onChange={setTank} />
        <NumberField label="Tours par train de pneus" value={tyreLaps} min={1} max={1000} step={1} onChange={setTyreLaps} />
        <NumberField label="Tours de marge" value={spare} min={0} max={10} step={0.5} onChange={setSpare} />
        <NumberField label="Temps perdu par arrêt (s)" value={stop} min={0} max={300} step={1} onChange={setStop} />
      </div>
      <p className="hint mt-3">
        Assetto Corsa ne dit pas combien de tours tient un train de pneus. Si tu le sais, écris-le : sinon laisse la
        case vide et seule l’essence compte.
      </p>
      <div aria-live="polite" className="card mt-4">
        {plan === undefined && <p>Il manque la durée, le temps au tour, la consommation ou le réservoir.</p>}
        {plan === null && <p>Le réservoir ne tient même pas un tour avec cette marge.</p>}
        {plan && <Result plan={plan} />}
        {plan && fuel && value !== null && (
          <button
            className="btn-outline self-start"
            onClick={() => onFuel({ [fuel.id]: value })}
          >
            Mettre {num(real(fuel, value))} L dans le setup
          </button>
        )}
        <Announced next={plan && perLap ? { stops: pitStops(plan), per_lap: perLap } : null} />
      </div>
    </section>
  )
}

/** Les arrêts que l'assistant vocal rappelle pendant la course. */
function Announced({ next }: { next: PitPlan | null }) {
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
  return (
    <>
      {laps.length > 0 && (
        <p>
          L’assistant vocal annonce {laps.length > 1 ? 'tes arrêts après les tours' : 'ton arrêt après le tour'}{' '}
          {new Intl.ListFormat('fr').format(laps.map(String))}.
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {next && next.stops.length > 0 && !same && (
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
    </>
  )
}

const LIMIT = {
  fuel: 'Le réservoir ne suffit pas pour toute la course.',
  tyres: 'Les pneus ne tiennent pas toute la course.',
}

function Result({ plan: { laps, fuel, relays, limit, totalMs } }: { plan: Strategy }) {
  const stops = relays.length - 1
  let done = 0
  return (
    <div>
      <h3>
        {stops === 0 ? 'Aucun arrêt' : stops === 1 ? 'Un arrêt' : `${stops} arrêts`}, {num(fuel)} L pour {laps}{' '}
        {laps > 1 ? 'tours' : 'tour'}
      </h3>
      <p className="hint">
        {limit && `${LIMIT[limit]} `}Durée prévue : {num(Math.floor(totalMs / 3_600_000))} h{' '}
        {String(Math.floor(totalMs / 60_000) % 60).padStart(2, '0')}, à {lapTime(totalMs / laps)} par tour, arrêts compris.
      </p>
      {relays.map((r, i) => {
        const after = done
        done += r.laps
        return (
          <div key={i} className="line">
            <b>{i === 0 ? 'Départ' : `Arrêt ${i}, après ${after} tours`}</b>
            <span>
              {num(r.fuel)} L{r.tyres && ', pneus neufs'}, puis {r.laps} {r.laps > 1 ? 'tours' : 'tour'}
            </span>
          </div>
        )
      })}
    </div>
  )
}
