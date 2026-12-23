import { useEffect, useMemo, useState } from 'react'
import { api, type LapRow, type SessionRow } from '../api'
import { Banner, Problem } from '../components/Banner'
import { Dialog } from '../components/Dialog'
import { Trend } from '../components/Trend'
import { DATE, LAP_STATUS, lapTime, num, seconds, SESSION_KIND } from '../format'

type OnAnalyse = (stint: number) => void

export function History({ onAnalyse }: { onAnalyse: OnAnalyse }) {
  const [sessions, setSessions] = useState<SessionRow[] | null>(null)
  const [selected, setSelected] = useState<number | null>(null)
  const [car, setCar] = useState('')
  const [track, setTrack] = useState('')
  const [problem, setProblem] = useState('')

  useEffect(() => {
    api.sessions().then(setSessions, (reason) => setProblem(`Historique illisible : ${reason}`))
  }, [])

  if (!sessions) return problem ? <Problem>{problem}</Problem> : null
  if (sessions.length === 0)
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Aucune séance pour l’instant</h1>
        <p className="hint mt-1.5">Roule un tour dans Assetto Corsa et il apparaîtra ici.</p>
      </main>
    )

  const shown = sessions.filter((s) => (!car || s.car_name === car) && (!track || s.track_name === track))
  const session = shown.find((s) => s.id === selected) ?? shown[0]
  // Les chronos ne se comparent que pour une même voiture sur un même circuit.
  const alike = sessions
    .filter((s) => s.car_name === session?.car_name && s.track_name === session.track_name)
    .flatMap((s) => (s.best_ms === null ? [] : [{ id: s.id, at: s.started_at, ms: s.best_ms }]))
    .reverse()
  const remove = (id: number) =>
    api.deleteSession(id).then(
      () => setSessions(sessions.filter((s) => s.id !== id)),
      (reason) => setProblem(String(reason)),
    )

  return (
    <>
      <Banner title={progress(alike, session)} text="Chaque stint reste enregistré avec son setup, ses tours et ton ressenti." />
      {problem && <Problem>{problem}</Problem>}
      <main className="flex flex-wrap">
        <section className="flex min-w-0 flex-[3_1_560px] flex-col gap-6 px-8 py-6">
          <div className="flex flex-wrap gap-5">
            <Filter label="Voiture" all="Toutes" names={sessions.map((s) => s.car_name)} value={car} onChange={setCar} />
            <Filter label="Circuit" all="Tous" names={sessions.map((s) => s.track_name)} value={track} onChange={setTrack} />
          </div>
          {session && alike.length > 1 && (
            <section>
              <h2 className="h2 mb-3">
                Meilleur tour à {session.track_name}, {session.car_name}
              </h2>
              <Trend points={alike} selected={session.id} onSelect={setSelected} />
            </section>
          )}
          {shown.length === 0 && <p>Tu n’as pas roulé avec cette voiture sur ce circuit.</p>}
          {shown.length > 0 && (
            <table className="table">
              <thead>
                <tr>
                  {['Date', 'Voiture', 'Circuit', 'Séance', 'Valides', 'Meilleur'].map((h) => <th key={h}>{h}</th>)}
                </tr>
              </thead>
              <tbody>
                {shown.map((s) => (
                  <tr key={s.id} className={s === session ? 'bg-accent' : 'hover:bg-mist'}>
                    <td>
                      <button className="pl-2 font-bold" aria-pressed={s === session} onClick={() => setSelected(s.id)}>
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
          )}
        </section>
        <aside className="min-w-0 flex-[2_1_420px] bg-mist px-8 py-6">
          {session && (
            <Detail
              key={session.id}
              session={session}
              onAnalyse={onAnalyse}
              onNote={(note) => setSessions(sessions.map((s) => (s.id === session.id ? { ...s, note } : s)))}
              onDelete={() => remove(session.id)}
            />
          )}
        </aside>
      </main>
    </>
  )
}

function progress(points: { ms: number }[], session?: SessionRow): string {
  const first = points[0]
  if (!session || !first || points.length < 2) return 'Tes séances.'
  const gained = first.ms - Math.min(...points.map((p) => p.ms))
  return gained > 0
    ? `${num(gained / 1000, 2)} s de mieux à ${session.track_name} en ${points.length} séances.`
    : `${points.length} séances à ${session.track_name}.`
}

interface FilterProps {
  label: string
  all: string
  names: string[]
  value: string
  onChange: (name: string) => void
}

function Filter({ label, all, names, value, onChange }: FilterProps) {
  const options = useMemo(() => [...new Set(names)].sort((a, b) => a.localeCompare(b, 'fr')), [names])
  return (
    <label className="inline-flex items-center gap-2 text-[15px]">
      <span className="text-muted">{label}</span>
      <select
        className="min-h-11 border-b-2 border-ink bg-transparent px-1 font-semibold"
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="">{all}</option>
        {options.map((name) => <option key={name}>{name}</option>)}
      </select>
    </label>
  )
}

interface DetailProps {
  session: SessionRow
  onAnalyse: OnAnalyse
  onNote: (note: string) => void
  onDelete: () => Promise<void>
}

function Detail({ session, onAnalyse, onNote, onDelete }: DetailProps) {
  const [laps, setLaps] = useState<LapRow[]>([])
  const [note, setNote] = useState(session.note)
  const [asking, setAsking] = useState(false)
  const [problem, setProblem] = useState('')
  useEffect(() => {
    api.laps(session.id).then(setLaps, (reason) => setProblem(`Tours illisibles : ${reason}`))
  }, [session.id])

  const keep = () => {
    if (note === session.note) return
    api.setNote(session.id, note).then(
      () => onNote(note),
      (reason) => setProblem(`Note non enregistrée : ${reason}`),
    )
  }
  const stints = [...Map.groupBy(laps, (lap) => lap.stint_id).entries()]
  return (
    <div className="flex flex-col gap-6">
      {problem && <p role="alert" className="font-semibold text-loss">{problem}</p>}
      {stints.map(([id, rows], index) => (
        <section key={id}>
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
      ))}
      <label className="font-semibold">
        Notes
        <textarea
          className="field mt-1.5 py-2"
          rows={4}
          placeholder="Météo, pneus, ce que tu as essayé…"
          value={note}
          onChange={(e) => setNote(e.target.value)}
          onBlur={keep}
        />
        <span className="hint font-normal">Enregistré quand tu quittes le champ.</span>
      </label>
      <button className="btn-outline self-start" onClick={() => setAsking(true)}>
        Supprimer la séance
      </button>
      {asking && (
        <Dialog title="Supprimer cette séance ?" onClose={() => setAsking(false)}>
          <p>Ses tours, ses notes et sa télémétrie seront effacés pour de bon. Les setups utilisés sont conservés.</p>
          <div className="mt-5 flex gap-2.5">
            <button className="btn" onClick={() => void onDelete().finally(() => setAsking(false))}>
              Supprimer
            </button>
            <button className="btn-outline" onClick={() => setAsking(false)}>
              Annuler
            </button>
          </div>
        </Dialog>
      )}
    </div>
  )
}
