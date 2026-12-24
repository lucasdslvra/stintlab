import { useState } from 'react'
import type { Setting, StintAnalysis } from '../api'
import { lapTime, num } from '../format'
import { strategy, type Strategy } from '../race'
import { NumberField } from './NumberField'

/** Usure à laquelle changer les pneus, à défaut de mieux, en points. */
const WORN = 5

interface Props {
  stint: StintAnalysis | null
  fuel: Setting | undefined
  onFuel: (values: Record<string, number>) => void
}

/** Essence, arrêts et pneus selon la durée de la course. */
export function RacePlanner({ stint, fuel, onFuel }: Props) {
  const analysis = stint?.analysis
  const laps = analysis?.laps ?? []
  const wear = Math.max(0, ...(analysis?.tyres ?? []).map((t) => t.wear ?? 0))

  const [timed, setTimed] = useState(true)
  const [duration, setDuration] = useState<number | null>(30)
  const [lap, setLap] = useState(() =>
    laps.length > 0 ? Math.round(laps.reduce((sum, l) => sum + l.time_ms, 0) / laps.length / 100) / 10 : null,
  )
  const [perLap, setPerLap] = useState(() =>
    analysis && analysis.fuel_per_lap > 0 ? Math.round(analysis.fuel_per_lap * 100) / 100 : null,
  )
  const [tank, setTank] = useState(() => stint?.tank || fuel?.range?.max || null)
  const [tyreLaps, setTyreLaps] = useState(() => (wear > 0 ? Math.max(1, Math.floor(WORN / wear)) : null))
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
  const start = plan?.relays[0]?.fuel ?? 0
  return (
    <section className="border-t-2 border-ink pt-5">
      <h2 className="h2">Calcul de course</h2>
      <p className="hint mt-0.5 mb-4">
        {analysis
          ? 'Rempli avec ton dernier stint. Tu peux tout changer.'
          : 'Roule un stint avec ce setup pour remplir ces cases, ou entre tes propres valeurs.'}
      </p>
      <div className="mb-4 flex gap-2" role="group" aria-label="Durée de la course">
        <button className="chip" aria-pressed={timed} onClick={() => setTimed(true)}>
          Course en minutes
        </button>
        <button className="chip" aria-pressed={!timed} onClick={() => setTimed(false)}>
          Course en tours
        </button>
      </div>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] items-end gap-4">
        <NumberField label={timed ? 'Durée (min)' : 'Durée (tours)'} value={duration} min={1} max={1500} step={1} onChange={setDuration} />
        <NumberField label="Temps au tour (s)" value={lap} min={1} max={1500} step={0.1} onChange={setLap} />
        <NumberField label="Essence par tour (L)" value={perLap} min={0.01} max={50} step={0.01} onChange={setPerLap} />
        <NumberField label="Réservoir (L)" value={tank} min={1} max={500} step={1} onChange={setTank} />
        <NumberField label="Un train de pneus (tours)" value={tyreLaps} min={1} max={1000} step={1} onChange={setTyreLaps} />
        <NumberField label="Tours de marge" value={spare} min={0} max={10} step={0.5} onChange={setSpare} />
        <NumberField label="Temps perdu par arrêt (s)" value={stop} min={0} max={300} step={1} onChange={setStop} />
      </div>
      <p className="hint mt-3">
        {wear > 0
          ? `Ton pneu le plus usé perd ${num(wear, 2)} % par tour. Le calcul propose d’en changer à ${WORN} % d’usure : ajuste selon la voiture.`
          : 'Usure des pneus non mesurée : laisse la case vide pour ne pas en tenir compte.'}
      </p>
      <div aria-live="polite" className="mt-5 border-t-2 border-ink pt-4">
        {plan === undefined && <p>Il manque la durée, le temps au tour, la consommation ou le réservoir.</p>}
        {plan === null && <p>Le réservoir ne tient même pas un tour avec cette marge.</p>}
        {plan && <Result plan={plan} />}
        {plan && fuel && (
          <button
            className="btn-outline mt-4"
            onClick={() => onFuel({ [fuel.id]: Math.min(fuel.range?.max ?? start, Math.max(fuel.range?.min ?? 1, start)) })}
          >
            Mettre {num(start)} L dans le setup
          </button>
        )}
      </div>
    </section>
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
    <>
      <h3 className="h2">
        {stops === 0 ? 'Aucun arrêt' : stops === 1 ? 'Un arrêt' : `${stops} arrêts`}, {num(fuel)} L pour {laps}{' '}
        {laps > 1 ? 'tours' : 'tour'}
      </h3>
      <p className="hint mt-0.5 mb-2.5">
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
    </>
  )
}
