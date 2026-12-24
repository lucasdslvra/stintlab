import { open, save } from '@tauri-apps/plugin-dialog'
import { useEffect, useMemo, useState, type FormEvent, type ReactNode } from 'react'
import { api, type Garage, type Setting, type Setup, type SetupRef, type Snapshot, type StintRow, type Trial } from '../api'
import { Banner, Problem } from '../components/Banner'
import { Changes } from '../components/Changes'
import { Weather } from '../components/Weather'
import { Dialog } from '../components/Dialog'
import { NumberField } from '../components/NumberField'
import { DATE, lapTime, num } from '../format'
import { atLeast, controls, differences, GROUPS, nextName, real, sameSetup, settingUnit, showPair, stepped, valuesOf } from '../setup'
import { conditions } from '../trials'
import { amount, inUnit } from '../units'

const FILTER = [{ name: 'Setup Assetto Corsa', extensions: ['ini'] }]
const refKey = ({ track, name }: SetupRef) => `${track}/${name}`
const isLast = (s: SetupRef) => s.name.toLowerCase() === 'last'

interface Props {
  snapshot: Snapshot
  onTune: () => void
}

export function Setups({ snapshot, onTune }: Props) {
  const [garage, setGarage] = useState<Garage | null>(null)
  const [stints, setStints] = useState<Trial[]>([])
  const [selected, setSelected] = useState<string | null>(null)
  const [search, setSearch] = useState('')
  const [here, setHere] = useState(true)
  const [problem, setProblem] = useState('')
  const [notice, setNotice] = useState('')
  const [version, setVersion] = useState(0)

  useEffect(() => {
    let current = true
    Promise.all([api.garage(), api.trials()]).then(
      ([g, s]) => {
        if (!current) return
        setGarage(g)
        setStints(s)
        setProblem('')
      },
      (reason) => current && setProblem(String(reason)),
    )
    return () => {
      current = false
    }
  }, [version, snapshot.setup])

  if (!garage)
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Setups</h1>
        <p className="hint mt-1.5">{problem || 'Lecture des setups…'}</p>
      </main>
    )

  const done = (file: SetupRef | null, text: string) => {
    if (file) {
      setSelected(refKey(file))
      setSearch('')
    }
    setNotice(text)
    setVersion(version + 1)
  }
  const importFile = async () => {
    try {
      const path = await open({ title: 'Importer un setup', filters: FILTER })
      if (!path) return
      const file = await api.importSetup(path)
      done(file, `« ${file.name} » est importé.`)
    } catch (reason) {
      setProblem(String(reason))
    }
  }

  const elsewhere = garage.files.some((f) => f.track !== garage.track && f.track !== 'generic')
  const files = garage.files.filter(
    (f) =>
      f.name.toLowerCase().includes(search.trim().toLowerCase()) &&
      (!here || f.track === garage.track || f.track === 'generic'),
  )
  const file =
    files.find((f) => refKey(f) === selected) ?? files.find((f) => sameSetup(f, garage.active)) ?? files[0]
  const temps = conditions(stints)
  const road = (f: SetupRef) => {
    const seen = temps.get(refKey(f))
    if (!seen) return '–'
    const [from, to] = [inUnit('temp', seen.from), amount('temp', seen.to)]
    return inUnit('temp', seen.to) === from ? to : `${from} à ${to}`
  }
  const best = (f: SetupRef) => {
    const times = stints.filter((s) => s.setup_name === f.name).map((s) => s.best_ms)
    return f.track === garage.track && times.length > 0 ? Math.min(...times) : null
  }
  return (
    <>
      <Banner title={`Tes setups pour la ${garage.car_name}.`} text="StintLab ne remplace jamais un fichier : chaque changement crée un nouveau setup.">
        <button className="btn-outline" onClick={() => void importFile()}>
          Importer
        </button>
      </Banner>
      {problem && <Problem>{problem}</Problem>}
      {notice && !problem && (
        <p role="status" className="border-b-2 border-ink px-8 py-3 font-semibold">
          {notice}
        </p>
      )}
      <main className="flex flex-wrap">
        <section className="min-w-0 flex-[3_1_560px] px-8 py-6">
          <Weather
            trials={stints.filter((t) => garage.files.some((f) => sameSetup(f, { track: t.setup_track ?? '', name: t.setup_name ?? '' })))}
            live={snapshot.live?.road_temp ?? null}
            active={garage.active}
            onPick={(f) => setSelected(refKey(f))}
          />
          <div className="mb-4 flex flex-wrap items-center gap-4">
            <input
              type="search"
              className="field max-w-xs"
              placeholder="Chercher un setup"
              aria-label="Chercher un setup"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
            {elsewhere && (
              <button className="chip" aria-pressed={here} onClick={() => setHere(!here)}>
                Ce circuit seulement
              </button>
            )}
          </div>
          {files.length === 0 ? (
            <p>
              {garage.files.length === 0
                ? 'Aucun setup pour cette voiture. Enregistres-en un dans le menu setup du jeu, ou importe un fichier.'
                : 'Aucun setup ne correspond.'}
            </p>
          ) : (
            <table className="table">
              <thead>
                <tr>{['Nom', 'Circuit', 'Modifié', 'Piste', 'Meilleur tour'].map((h) => <th key={h}>{h}</th>)}</tr>
              </thead>
              <tbody>
                {files.map((f) => {
                  const time = best(f)
                  return (
                    <tr key={refKey(f)} className={f === file ? 'bg-accent' : 'hover:bg-mist'}>
                      <td>
                        <button className="pl-2 text-left font-bold" aria-pressed={f === file} onClick={() => setSelected(refKey(f))}>
                          {f.name}
                        </button>{' '}
                        {sameSetup(f, garage.active) && <span className="tag bg-ink text-white">actif</span>}
                        {isLast(f) && <span className="tag">réécrit par le jeu</span>}
                      </td>
                      <td>{f.track === 'generic' ? 'Tous' : f.track === garage.track ? garage.track_name : f.track}</td>
                      <td>{DATE.format(f.modified * 1000)}</td>
                      <td>{road(f)}</td>
                      <td className="font-bold">{time === null ? '–' : lapTime(time)}</td>
                    </tr>
                  )
                })}
              </tbody>
            </table>
          )}
        </section>
        <aside className="min-w-0 flex-[2_1_460px] bg-mist px-8 py-6">
          {file && (
            <Detail
              key={refKey(file)}
              {...{ garage, file, stints, onTune }}
              onDone={done}
              onProblem={(reason) => setProblem(String(reason))}
            />
          )}
        </aside>
      </main>
    </>
  )
}

interface DetailProps {
  garage: Garage
  file: SetupRef
  stints: StintRow[]
  onTune: () => void
  onDone: (file: SetupRef | null, notice: string) => void
  onProblem: (reason: unknown) => void
}

function Detail({ garage, file, stints, onTune, onDone, onProblem }: DetailProps) {
  const [setup, setSetup] = useState<Setup | null>(null)
  const [otherKey, setOther] = useState('')
  const [other, setOtherSetup] = useState<Setup | null>(null)
  const [dialog, setDialog] = useState<'copy' | 'variant' | 'delete' | null>(null)
  const active = sameSetup(file, garage.active)

  useEffect(() => {
    let current = true
    api.setup(file).then((s) => current && setSetup(s), onProblem)
    return () => {
      current = false
    }
    // Monté de nouveau pour chaque fichier.
  }, [])

  const rivals = garage.files.filter((f) => !sameSetup(f, file))
  const rival = rivals.find((f) => refKey(f) === otherKey) ?? null
  useEffect(() => {
    if (!rival) return setOtherSetup(null)
    let current = true
    api.setup(rival).then((s) => current && setOtherSetup(s), onProblem)
    return () => {
      current = false
    }
  }, [otherKey])

  const changes = useMemo(
    () => (setup && other ? differences(other.settings, valuesOf(setup.settings)) : null),
    [setup, other],
  )
  const attempt = async (action: () => Promise<void>) => {
    try {
      await action()
      setDialog(null)
    } catch (reason) {
      onProblem(reason)
    }
  }
  const use = () =>
    attempt(async () => {
      await api.useSetup(file)
      onDone(file, `« ${file.name} » est le setup actif. Charge-le aussi dans le jeu.`)
    })
  const exportFile = () =>
    attempt(async () => {
      const path = await save({ title: 'Exporter le setup', defaultPath: `${file.name}.ini`, filters: FILTER })
      if (!path) return
      await api.exportSetup(file, path)
      onDone(null, `« ${file.name} » est exporté.`)
    })

  return (
    <div className="flex flex-col gap-5">
      <h2 className="text-[32px] leading-tight font-extrabold [font-stretch:88%]">{file.name}</h2>
      <div className="flex flex-wrap gap-2.5">
        {active ? (
          <button className="btn" onClick={onTune}>
            Régler
          </button>
        ) : (
          <button className="btn" onClick={() => void use()}>
            Utiliser ce setup
          </button>
        )}
        {setup?.limits_known && (
          <button className="btn-outline" onClick={() => setDialog('variant')}>
            Décliner
          </button>
        )}
        <button className="btn-outline" onClick={() => setDialog('copy')}>
          Dupliquer
        </button>
        <button className="btn-outline" onClick={() => void exportFile()}>
          Exporter
        </button>
        {!isLast(file) && (
          <button className="btn-outline" onClick={() => setDialog('delete')}>
            Supprimer
          </button>
        )}
      </div>
      {rivals.length > 0 && (
        <label className="flex items-center gap-2 text-[15px]">
          <span className="text-muted">Comparer avec</span>
          <select
            className="min-h-11 min-w-0 border-b-2 border-ink bg-transparent px-1 font-semibold"
            value={rival ? otherKey : ''}
            onChange={(e) => setOther(e.target.value)}
          >
            <option value="">aucun</option>
            {rivals.map((f) => (
              <option key={refKey(f)} value={refKey(f)}>
                {f.name}
                {f.track === garage.track ? '' : ` (${f.track === 'generic' ? 'tous circuits' : f.track})`}
              </option>
            ))}
          </select>
        </label>
      )}
      {changes ? (
        <Changes list={changes} empty="C’est le même setup, aucune différence." effects />
      ) : (
        setup && <Values settings={setup.settings} />
      )}
      {setup && !setup.limits_known && (
        <p className="hint">Les données de cette voiture manquent ou sont protégées : ses limites restent inconnues,
          donc StintLab ne modifie pas ses setups.</p>
      )}
      {dialog === 'copy' && (
        <NameDialog
          title="Dupliquer le setup"
          initial={nextName({ ...garage, active: file })}
          onClose={() => setDialog(null)}
          onSubmit={async (name) => {
            const copy = await api.createSetup(file, name, [])
            onDone(copy, `« ${copy.name} » est créé.`)
            setDialog(null)
          }}
        >
          <p className="hint">La copie est rangée avec les setups de {garage.track_name}.</p>
        </NameDialog>
      )}
      {dialog === 'variant' && setup && (
        <Variant
          {...{ file, setup, garage, stints }}
          onClose={() => setDialog(null)}
          onDone={(made) => {
            onDone(made, `« ${made.name} » est créé.`)
            setDialog(null)
          }}
        />
      )}
      {dialog === 'delete' && (
        <Dialog title={`Supprimer « ${file.name} » ?`} onClose={() => setDialog(null)}>
          <p>Le fichier part dans la corbeille de Windows. Les séances roulées avec restent dans l’historique.</p>
          <div className="mt-5 flex gap-2.5">
            <button
              className="btn"
              onClick={() =>
                void attempt(async () => {
                  await api.deleteSetup(file)
                  onDone(null, `« ${file.name} » est dans la corbeille.`)
                })
              }
            >
              Supprimer
            </button>
            <button className="btn-outline" onClick={() => setDialog(null)}>
              Annuler
            </button>
          </div>
        </Dialog>
      )}
    </div>
  )
}

function Values({ settings }: { settings: Setting[] }) {
  const all = controls(settings)
  return GROUPS.map(({ id, label, kinds }) => {
    const rows = all.filter((c) => kinds.includes(c.kind))
    if (rows.length === 0) return null
    return (
      <section key={id}>
        <h3 className="mb-1 font-bold">{label}</h3>
        {rows.map((c) => (
          <div key={c.key} className="flex justify-between gap-3 border-t border-[#c9c9c4] py-1.5">
            <span>{c.name}</span>
            <span className="tabular-nums">
              <b>{showPair(c.settings, (s) => s.value)}</b> {settingUnit(c.settings[0]!)}
            </span>
          </div>
        ))}
      </section>
    )
  })
}

interface NameDialogProps {
  title: string
  initial: string
  submit?: string
  onClose: () => void
  onSubmit: (name: string) => Promise<void>
  children?: ReactNode
}

function NameDialog({ title, initial, submit = 'Créer le fichier', onClose, onSubmit, children }: NameDialogProps) {
  const [name, setName] = useState(initial)
  const [problem, setProblem] = useState('')
  const send = (e: FormEvent) => {
    e.preventDefault()
    onSubmit(name.trim()).catch((reason) => setProblem(String(reason)))
  }
  return (
    <Dialog title={title} onClose={onClose}>
      <form onSubmit={send} className="flex flex-col gap-4">
        {children}
        <label className="font-semibold">
          Nom
          <input className="field mt-1.5" value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        {problem && <Problem>{problem}</Problem>}
        <div className="flex gap-2.5">
          <button className="btn">{submit}</button>
          <button type="button" className="btn-outline" onClick={onClose}>
            Annuler
          </button>
        </div>
      </form>
    </Dialog>
  )
}

interface VariantProps {
  file: SetupRef
  setup: Setup
  garage: Garage
  stints: StintRow[]
  onClose: () => void
  onDone: (file: SetupRef) => void
}

/** Un setup de qualif ou de course à partir d'un autre. */
function Variant({ file, setup, garage, stints, onClose, onDone }: VariantProps) {
  const [race, setRace] = useState(false)
  const [laps, setLaps] = useState(15)
  const [perLap, setPerLap] = useState<number | null>(null)
  const [measured, setMeasured] = useState(false)
  const [extras, setExtras] = useState(false)
  const latest = stints[0]?.id

  useEffect(() => {
    if (latest === undefined) return
    let current = true
    void api.analyse(latest).then((s) => {
      const used = s?.analysis?.fuel_per_lap ?? 0
      if (!current || used <= 0) return
      setPerLap(Math.round(used * 100) / 100)
      setMeasured(true)
    }, () => {
      // Pas de mesure : le pilote donne sa consommation.
    })
    return () => {
      current = false
    }
  }, [latest])

  // Qualif : un tour de sortie, deux tours rapides, un tour de rentrée.
  const distance = race ? laps + 1 : 4
  const values: Record<string, number> = {}
  const fuel = setup.settings.find((s) => s.kind === 'fuel')
  if (fuel && perLap !== null) {
    const value = atLeast(fuel, distance * perLap + 1)
    if (value !== null) values[fuel.id] = value
  }
  if (extras)
    for (const s of setup.settings) {
      if (s.kind === 'camber' && race) values[s.id] = stepped(s, s.value, 3)
      if (s.kind === 'wing' && s.axle === 'rear') values[s.id] = stepped(s, s.value, race ? 1 : -1)
    }
  const changes = differences(setup.settings, (id) => values[id])
  const short = fuel && perLap !== null && fuel.id in values && real(fuel, values[fuel.id]!) < distance * perLap

  return (
    <NameDialog
      key={String(race)}
      title={`Décliner « ${file.name} »`}
      initial={`${isLast(file) ? 'stint' : file.name}-${race ? 'course' : 'qualif'}`}
      onClose={onClose}
      onSubmit={async (name) => onDone(await api.createSetup(file, name, Object.entries(values)))}
    >
      <div role="group" aria-label="Type de setup" className="flex self-start rounded ring-2 ring-ink ring-inset">
        {[false, true].map((r) => (
          <button
            key={String(r)}
            type="button"
            aria-pressed={race === r}
            onClick={() => setRace(r)}
            className="min-h-11 rounded px-4 font-bold aria-pressed:bg-ink aria-pressed:text-white"
          >
            {r ? 'Course' : 'Qualif'}
          </button>
        ))}
      </div>
      <p>
        {race
          ? 'Assez d’essence pour la course, avec un tour de marge.'
          : 'Peu d’essence, pour deux tours rapides avec la sortie et la rentrée.'}
      </p>
      <div className="flex flex-wrap gap-4">
        {race && (
          <NumberField label="Tours de course" value={laps} min={1} max={300} step={1} onChange={(v) => setLaps(v ?? 1)} />
        )}
        <NumberField label="Litres par tour" value={perLap} min={0.1} max={20} step={0.01} onChange={setPerLap} />
      </div>
      <p className="hint">
        {measured
          ? 'Consommation mesurée sur ton dernier stint : tu peux la corriger.'
          : 'Indique la consommation : aucun stint sur ce circuit ne permet de la mesurer.'}
      </p>
      <label className="flex items-start gap-3">
        <input type="checkbox" className="mt-1 size-5 accent-ink" checked={extras} onChange={(e) => setExtras(e.target.checked)} />
        <span>
          {race
            ? 'Ménager les pneus et stabiliser l’arrière : un peu moins de carrossage, un peu plus d’aileron.'
            : 'Gagner en ligne droite : un peu moins d’aileron arrière.'}
        </span>
      </label>
      <Changes list={changes} empty={`Rien ne change encore par rapport à « ${file.name} ».`} />
      {short && (
        <p className="font-semibold">
          Le réservoir ne suffit pas pour {num(distance)} tours : prévois un arrêt.
        </p>
      )}
      <p className="hint">Rangé avec les setups de {garage.track_name}.</p>
    </NameDialog>
  )
}
