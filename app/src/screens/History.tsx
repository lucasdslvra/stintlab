import { useEffect, useState } from 'react'
import { api, type LapRow, type SessionRow } from '../api'
import { LAP_STATUS, lapTime, seconds, SESSION_KIND } from '../format'

const DATE = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'short' })

type OnAnalyse = (stint: number) => void

export function History({ onAnalyse }: { onAnalyse: OnAnalyse }) {
  const [sessions, setSessions] = useState<SessionRow[] | null>(null)
  const [selected, setSelected] = useState<number | null>(null)
  const [problem, setProblem] = useState('')

  useEffect(() => {
    api.sessions().then(
      (rows) => {
        setSessions(rows)
        setSelected(rows[0]?.id ?? null)
      },
      (reason) => setProblem(String(reason)),
    )
  }, [])

  if (problem) return <p role="alert" className="px-8 py-6">Historique illisible : {problem}</p>
  if (!sessions) return null
  if (sessions.length === 0)
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Aucune session pour l’instant</h1>
        <p className="hint mt-1.5">Roule un tour dans Assetto Corsa et il apparaîtra ici.</p>
      </main>
    )

  return (
    <main className="flex min-h-full flex-wrap">
      <section className="min-w-0 flex-[3_1_560px] px-8 py-6">
        <h1 className="h2 mb-2.5">Sessions</h1>
        <table className="table">
          <thead>
            <tr>
              {['Date', 'Voiture', 'Circuit', 'Séance', 'Valides', 'Meilleur'].map((h) => <th key={h}>{h}</th>)}
            </tr>
          </thead>
          <tbody>
            {sessions.map((s) => (
              <tr key={s.id} className={s.id === selected ? 'bg-accent' : 'hover:bg-mist'}>
                <td>
                  <button className="pl-2 font-bold" aria-pressed={s.id === selected} onClick={() => setSelected(s.id)}>
                    {DATE.format(s.started_at * 1000)}
                  </button>
                </td>
                <td>{s.car_name}</td>
                <td>{s.track_name}</td>
                <td>{SESSION_KIND[s.kind]}</td>
                <td>{s.valid_laps} sur {s.laps}</td>
                <td className="font-bold">{s.best_ms === null ? '–' : lapTime(s.best_ms)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <aside className="min-w-0 flex-[2_1_420px] bg-mist px-8 py-6">
        {selected !== null && <SessionLaps key={selected} session={selected} onAnalyse={onAnalyse} />}
      </aside>
    </main>
  )
}

function SessionLaps({ session, onAnalyse }: { session: number; onAnalyse: OnAnalyse }) {
  const [laps, setLaps] = useState<LapRow[]>([])
  const [problem, setProblem] = useState('')
  useEffect(() => {
    api.laps(session).then(setLaps, (reason) => setProblem(String(reason)))
  }, [session])

  const stints = [...Map.groupBy(laps, (lap) => lap.stint_id).entries()]
  if (problem) return <p role="alert">Tours illisibles : {problem}</p>
  return stints.map(([id, rows], index) => (
    <section key={id} className="mb-6">
      <div className="mb-2.5 flex items-center justify-between gap-4">
        <h2 className="h2">Stint {index + 1}</h2>
        {rows.some((lap) => lap.status === 'valid') && (
          <button className="btn-outline" onClick={() => onAnalyse(id)}>
            Analyser
          </button>
        )}
      </div>
      <table className="table">
        <tbody>
          {rows.map((lap) => (
            <tr key={lap.id}>
              <td className="font-bold">{lap.number}</td>
              <td className="font-bold">{lapTime(lap.time_ms)}</td>
              <td className="text-[15px] text-muted">{lap.sectors.map(seconds).join(' · ')}</td>
              <td>
                <span className={`tag ${LAP_STATUS[lap.status].className}`}>{LAP_STATUS[lap.status].label}</span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  ))
}
