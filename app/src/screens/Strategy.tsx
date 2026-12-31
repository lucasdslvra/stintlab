import { useDeferredValue, useEffect, useMemo, useState, type ReactNode } from 'react'
import { api, type Setting, type Snapshot, type StintAnalysis, type StintRow } from '../api'
import { Announced } from '../components/Announced'
import { Banner } from '../components/Banner'
import { Duels, Powers } from '../components/Duels'
import { NumberField } from '../components/NumberField'
import { RivalsModule } from '../components/RivalsModule'
import { DATE, lapTime, num } from '../format'
import { CLOSE_MS, pitStops, strategies, type Progress, type RacePlan, type Refuel, type Strategy as Option } from '../race'
import { atLeast, real } from '../setup'
import { filled, keepTyped, MEASURED, planOf, readTyped, type Inputs, type Measures } from '../strategy'
import { paceOf, usualWeight, WEAR_LAPS } from '../wear'

interface Loaded {
  /** Voiture et circuit, pour garder les cases de chacun. */
  place: string
  stints: StintRow[]
  fuel: Setting | null
}

async function load(): Promise<Loaded> {
  const garage = await api.garage().catch(() => null)
  if (!garage) return { place: '', stints: [], fuel: null }
  const [stints, setup] = await Promise.all([
    api.stints().catch(() => []),
    garage.active ? api.setup(garage.active).catch(() => null) : null,
  ])
  return {
    place: `${garage.car_name}/${garage.track_name}`,
    stints,
    fuel: setup?.settings.find((s) => s.kind === 'fuel') ?? null,
  }
}

interface Props {
  snapshot: Snapshot
  /** Met cette essence dans le setup, en litres. */
  onFuel: (litres: number) => void
}

export function Strategy({ snapshot, onFuel }: Props) {
  const [loaded, setLoaded] = useState<Loaded | null>(null)
  const laps = snapshot.stint.valid
  const session = snapshot.session
  useEffect(() => {
    let current = true
    void load().then((l) => current && setLoaded(l))
    return () => {
      current = false
    }
  }, [laps, snapshot.setup, session?.car, session?.track_name])
  if (!loaded) return <p className="hint px-4 py-3.5" role="status">Lecture des stints…</p>
  return <Planner key={loaded.place} {...loaded} {...{ snapshot, onFuel }} />
}

/** Le stint le plus long mesure le mieux l'usure ; à égalité, le plus récent. */
const longest = (stints: StintRow[]) =>
  stints.reduce<StintRow | null>((best, s) => (!best || s.valid_laps > best.valid_laps ? s : best), null)

function Planner({ place, stints, fuel, snapshot, onFuel }: Loaded & Props) {
  const [typed, setTyped] = useState(() => readTyped(place))
  const [picked, setPicked] = useState<number | null>(null)
  const [chosen, setChosen] = useState<number | null>(null)
  const [follow, setFollow] = useState(true)
  const [gaps, setGaps] = useState<{ ahead: number | null; behind: number | null }>({ ahead: null, behind: null })

  const reference = stints.find((s) => s.id === picked) ?? longest(stints)
  const stint = useStint(reference)
  const measures = useMemo(() => measured(stint, fuel), [stint, fuel])
  const inputs = useMemo(() => filled(typed, measures, snapshot.demo), [typed, measures, snapshot.demo])
  const save = (all: Partial<Inputs>) => {
    setTyped(all)
    if (place) keepTyped(place, all)
  }
  const set = (next: Partial<Inputs>) => save({ ...typed, ...next })

  const progress = useProgress(snapshot)
  const base = useMemo(() => planOf(inputs), [inputs])
  const started = progress !== null && progress.laps > 0
  // Sans l'heure du départ, une course en minutes ne se suit pas.
  const known = started && progress.age !== null && (!inputs.timed || progress.ms !== null)
  const live = follow && known
  const plan = useMemo((): RacePlan | null => {
    if (!base || !live) return base
    return { ...base, from: { ...progress, age: progress.age!, ms: progress.ms ?? 0 } }
  }, [base, live, progress])
  // Le calcul d'une longue course ne doit pas retenir la frappe.
  const wanted = useDeferredValue(plan)
  const found = useMemo(() => (wanted ? strategies(wanted) : null), [wanted])
  const best = found?.options[0]
  // Mon arrêt passé n'est plus dans le plan : son coût sert encore à juger ceux des autres.
  const usualMs = useMemo(() => {
    if (!live || !base) return 0
    return strategies(base).options[0]?.stops[0]?.lostMs ?? base.laneMs + base.tyreMs
  }, [live, base])
  const shown = found?.options.find((o) => o.stops.length === chosen) ?? best
  const race = snapshot.race

  return (
    <>
      <Banner title={title(wanted, best)} text={wanted && best ? subtitle(wanted, best, found.sure, found.options[1]) : undefined}>
        {started && (
          <div className="segments" role="group" aria-label="Point de départ du calcul">
            <button aria-pressed={!live} onClick={() => setFollow(false)}>
              Course entière
            </button>
            <button aria-pressed={live} disabled={!known} title={known ? undefined : 'StintLab n’a pas vu le départ'} onClick={() => setFollow(true)}>
              En direct, tour {progress.laps + 1}
            </button>
          </div>
        )}
      </Banner>
      <main className="screen">
        <section className="pane">
          {wanted && best && shown && (
            <>
              {live && race && (
                <section className="flex flex-col gap-3">
                  <h2 className="h2">Face aux adversaires</h2>
                  <Duels race={race} plan={wanted} best={best} usualMs={usualMs} gaps={gaps} onGaps={setGaps} />
                </section>
              )}
              <section>
                <h2 className="h2">Stratégies possibles</h2>
                {found.options.map((o) => (
                  <Row key={o.stops.length} option={o} plan={wanted} on={o === shown} onPick={() => setChosen(o.stops.length)} />
                ))}
                <p className="hint mt-2 flex flex-wrap gap-x-4">
                  <span>La couleur change avec les pneus.</span>
                  <span>Le trait bleu montre les tours où l’arrêt coûte au plus 2 s.</span>
                </p>
              </section>
              <Detail {...{ plan: wanted, usualMs, fuel, onFuel }} option={shown} />
              {!live && (
                <section className="flex flex-col gap-2">
                  <h2 className="h2">Undercut et overcut</h2>
                  <Powers plan={wanted} best={shown} />
                  <p className="hint">Pendant la course, cette partie suit la voiture de devant et celle de derrière.</p>
                </section>
              )}
            </>
          )}
          {!base && (
            <p className="card">Il manque la durée, le temps au tour, la consommation ou le réservoir. Roule un stint, ou écris-les à droite.</p>
          )}
          {wanted && !best && (
            <p className="card">
              Aucune stratégie ne respecte tout : regarde le réservoir, les tours par train de pneus, la fenêtre d’arrêt
              et la durée maxi au volant.
            </p>
          )}
          {!snapshot.demo && <RivalsModule />}
        </section>
        <aside className="sheet">
          <Fields {...{ inputs, set, stints, reference, stint, measures, demo: snapshot.demo }} announced={race?.race_laps ?? 0} onPick={setPicked}
            onMeasured={
              MEASURED.some((name) => name in typed)
                ? () => save(Object.fromEntries(Object.entries(typed).filter(([name]) => !measuredHere(name))))
                : null
            }
          />
        </aside>
      </main>
    </>
  )
}

const measuredHere = (name: string) => (MEASURED as readonly string[]).includes(name)

function useStint(row: StintRow | null): StintAnalysis | null {
  const [stint, setStint] = useState<StintAnalysis | null>(null)
  const [id, laps] = [row?.id, row?.valid_laps]
  useEffect(() => {
    if (id === undefined) return setStint(null)
    let current = true
    api.analyse(id).then(
      (s) => current && setStint(s),
      () => current && setStint(null),
    )
    return () => {
      current = false
    }
  }, [id, laps])
  return stint
}

function measured(stint: StintAnalysis | null, fuel: Setting | null): Measures | null {
  const analysis = stint?.analysis
  if (!analysis || analysis.laps.length === 0) return null
  const tank = stint.tank || (fuel?.range ? real(fuel, fuel.range.max) : 0)
  const mean = analysis.laps.reduce((sum, l) => sum + l.time_ms, 0) / analysis.laps.length
  const weightMs = analysis.fuel_per_lap > 0 ? usualWeight(mean) : 0
  return { pace: paceOf(analysis, tank, weightMs), weightMs, perLap: analysis.fuel_per_lap, tank }
}

type Where = Omit<Progress, 'age' | 'ms'> & { age: number | null; ms: number | null }

/** Où en est la course, relu à chaque tour et à chaque sortie des stands. */
function useProgress({ race, live }: Snapshot): Where | null {
  const [where, setWhere] = useState<Where | null>(null)
  const [racing, laps, stops, age] = [race !== null, race?.laps, race?.stops, race?.age]
  const parked = live?.in_pit
  useEffect(() => {
    if (!race || !live) return setWhere(null)
    setWhere({ laps: race.laps, fuel: live.fuel, age: race.age, stops: race.stops, ms: race.ms })
    // Le reste change à chaque image, et le calcul n'en a pas besoin si souvent.
  }, [racing, laps, stops, age, parked])
  return where
}

const list = new Intl.ListFormat('fr')
const count = (n: number) => (n === 0 ? 'Aucun arrêt' : n === 1 ? 'Un arrêt' : `${n} arrêts`)

function title(plan: RacePlan | null, best: Option | undefined): string {
  if (!plan) return 'Stratégie de course'
  if (!best) return 'Aucune stratégie possible'
  const n = best.stops.length
  const more = plan.from && n > 0 ? (n === 1 ? 'Encore un arrêt' : `Encore ${n} arrêts`) : count(n)
  if (n === 0) return plan.from ? 'Plus d’arrêt : va au bout' : more
  const laps = best.stops.map((s) => String(s.after))
  return n > 6 ? more : `${more}, après ${n > 1 ? 'les tours' : 'le tour'} ${list.format(laps)}`
}

function subtitle(plan: RacePlan, best: Option, sure: boolean, second: Option | undefined): string {
  const total = `${best.laps} tours, ${span((plan.from?.ms ?? 0) + best.totalMs)} de course.`
  if (!second) return total
  if (second.behindMs < CLOSE_MS)
    return `${total} ${count(second.stops.length)} se vaut presque : ${num(second.behindMs / 1000, 1)} s d’écart, trop peu pour trancher.`
  if (!sure) return `${total} Choix fragile : avec une usure 30 % plus faible ou plus forte, un autre nombre d’arrêts passe devant.`
  return `${total} Le choix tient même si l’usure est 30 % plus faible ou plus forte.`
}

/** 5 430 000 → « 1 h 30 min » */
function span(ms: number): string {
  const minutes = Math.round(ms / 60_000)
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`
}

function Row({ option, plan, on, onPick }: { option: Option; plan: RacePlan; on: boolean; onPick: () => void }) {
  const start = plan.from?.laps ?? 0
  const left = option.laps - start
  const at = (lap: number) => `${((lap - start) / left) * 100}%`
  let sets = 0
  return (
    <button
      aria-pressed={on}
      onClick={onPick}
      className="grid w-full grid-cols-[110px_minmax(0,1fr)_90px] items-center gap-x-4 border-b border-line px-2 py-2.5 text-left hover:bg-panel aria-pressed:bg-accent-soft"
    >
      <b>{count(option.stops.length)}</b>
      <span className="relative block pb-1.5">
        <span className="flex gap-0.5">
          {option.relays.map((r, i) => {
            if (r.tyres) sets += 1
            return (
              <span
                key={i}
                style={{ flex: `${r.laps} 1 0` }}
                className={`min-w-0 overflow-hidden rounded-xs py-0.5 text-center text-sm tabular-nums ${sets % 2 ? 'bg-[#4d6275] text-white' : 'bg-solid text-soft'}`}
              >
                {option.relays.length <= 12 && r.laps}
              </span>
            )
          })}
        </span>
        {option.stops.map((s) => (
          <span
            key={s.after}
            className="absolute bottom-0 h-0.5 bg-link"
            style={{ left: at(s.window[0]), width: `max(2px, calc(${at(s.window[1])} - ${at(s.window[0])}))` }}
          />
        ))}
      </span>
      <span className="text-right tabular-nums">
        {option.behindMs < 50 ? <span className="tag tag-good">la meilleure</span> : `+${num(option.behindMs / 1000, 1)} s`}
      </span>
    </button>
  )
}

interface DetailProps {
  plan: RacePlan
  option: Option
  usualMs: number
  fuel: Setting | null
  onFuel: (litres: number) => void
}

function Detail({ plan, option, usualMs, fuel, onFuel }: DetailProps) {
  const first = option.relays[0]!
  const value = fuel && !plan.from ? atLeast(fuel, first.fuel) : null
  return (
    <section>
      <h2 className="h2">Le plan, arrêt par arrêt</h2>
      <table className="table">
        <thead>
          <tr>
            <th>Quand</th>
            <th>Fenêtre</th>
            <th>À faire</th>
            <th>Temps perdu</th>
            <th>Relais</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <td>{plan.from ? `Maintenant, tour ${plan.from.laps + 1}` : 'Départ'}</td>
            <td />
            <td>{plan.from ? `${num(plan.from.fuel, 1)} L à bord` : `${num(first.fuel)} L`}</td>
            <td />
            <td>{turns(first.laps)}</td>
          </tr>
          {option.stops.map((s, i) => {
            const r = option.relays[i + 1]!
            const jobs = [r.fuel > 0 && `${num(r.fuel)} L`, r.tyres && 'pneus neufs', r.driver && 'autre pilote'].filter(Boolean)
            return (
              <tr key={s.after}>
                <td>
                  Après le tour {s.after} <span className="hint">({span(s.atMs)})</span>
                </td>
                <td>{s.window[0] === s.window[1] ? `tour ${s.after}` : `tours ${s.window[0]} à ${s.window[1]}`}</td>
                <td>{jobs.length > 0 ? jobs.join(', ') : 'passage seul'}</td>
                <td>{num(s.lostMs / 1000)} s</td>
                <td>{turns(r.laps)}</td>
              </tr>
            )
          })}
        </tbody>
      </table>
      {fuel && value !== null && (
        <button className="btn-outline mt-3" onClick={() => onFuel(first.fuel)}>
          Mettre {num(real(fuel, value))} L dans le setup
        </button>
      )}
      <Announced
        next={{
          stops: pitStops(option),
          done: plan.from?.stops ?? 0,
          per_lap: plan.perLap,
          wear_ms: plan.wearMs,
          cold_ms: plan.coldMs,
          usual_ms: usualMs || (option.stops[0]?.lostMs ?? 0),
        }}
      />
    </section>
  )
}

const turns = (n: number) => `${n} ${n > 1 ? 'tours' : 'tour'}`

interface FieldsProps {
  inputs: Inputs
  set: (next: Partial<Inputs>) => void
  stints: StintRow[]
  reference: StintRow | null
  stint: StintAnalysis | null
  measures: Measures | null
  demo: boolean
  /** Tours de la course annoncés par le jeu, 0 si inconnus. */
  announced: number
  onPick: (stint: number) => void
  /** Reprend les mesures du stint. `null` si rien n'a été changé. */
  onMeasured: (() => void) | null
}

const REFUEL: [Refuel, string][] = [['free', 'Libre'], ['required', 'Obligatoire'], ['forbidden', 'Interdit']]
const GRID = 'grid grid-cols-2 items-end gap-x-4 gap-y-3 pt-3'

function Fields({ inputs, set, stints, reference, stint, measures, demo, announced, onPick, onMeasured }: FieldsProps) {
  type Numbers = { [K in keyof Inputs]: Inputs[K] extends number | null ? K : never }[keyof Inputs]
  const field = (name: Numbers, label: string, min: number, max: number, step: number) => (
    <NumberField {...{ label, min, max, step }} value={inputs[name]} onChange={(value) => set({ [name]: value })} />
  )
  const unit = inputs.timed ? 'min' : 'tours'
  const laps = stint?.analysis?.laps.length ?? 0
  return (
    <>
      <section>
        <h2 className="h2">Course</h2>
        <div className="segments mt-3" role="group" aria-label="Durée de la course">
          <button aria-pressed={inputs.timed} onClick={() => set({ timed: true })}>
            En minutes
          </button>
          <button aria-pressed={!inputs.timed} onClick={() => set({ timed: false })}>
            En tours
          </button>
        </div>
        <div className={GRID}>
          {field('duration', `Durée (${unit})`, 1, 1500, 1)}
          {field('spare', 'Essence en plus (tours)', 0, 10, 0.5)}
        </div>
        {inputs.timed && (
          <Check on={inputs.extraLap} onChange={(extraLap) => set({ extraLap })}>
            Un tour de plus une fois le temps écoulé
          </Check>
        )}
        {announced > 0 && (inputs.timed || inputs.duration !== announced) && (
          <button className="link mt-2" onClick={() => set({ timed: false, duration: announced })}>
            Prendre la course du jeu : {announced} tours
          </button>
        )}
      </section>
      <section>
        <h2 className="h2">Règlement</h2>
        <div className={GRID}>
          {field('stops', 'Arrêts obligatoires', 0, 20, 1)}
          {field('tyreChanges', 'Changements de pneus', 0, 20, 1)}
          {(inputs.stops ?? 0) > 0 && (
            <>
              {field('from', `Stands ouverts dès (${unit})`, 0, 1500, 1)}
              {field('to', `et jusqu’à (${unit})`, 0, 1500, 1)}
            </>
          )}
          {field('driverChanges', 'Changements de pilote', 0, 20, 1)}
          {field('driverMinutes', 'Maxi d’affilée au volant (min)', 1, 1500, 1)}
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <span className="font-medium">Ravitaillement</span>
          <div className="segments" role="group" aria-label="Ravitaillement">
            {REFUEL.map(([value, label]) => (
              <button key={value} aria-pressed={inputs.refuel === value} onClick={() => set({ refuel: value })}>
                {label}
              </button>
            ))}
          </div>
        </div>
        {((inputs.driverChanges ?? 0) > 0 || inputs.driverMinutes !== null) && (
          <p className="hint mt-2">
            Assetto Corsa ne gère pas lui-même le changement de pilote : c’est le serveur de ta ligue qui le permet.
          </p>
        )}
      </section>
      <section>
        <div className="heading">
          <h2>Voiture et pneus</h2>
          {onMeasured && (
            <button className="link text-sm" onClick={onMeasured}>
              Reprendre les mesures
            </button>
          )}
        </div>
        {stints.length > 0 && reference && (
          <label className="mt-3 flex items-center gap-2">
            <span className="text-muted">Mesuré sur</span>
            <select className="select min-w-0 flex-1" value={reference.id} onChange={(e) => onPick(Number(e.target.value))}>
              {stints.map((s) => (
                <option key={s.id} value={s.id}>
                  {turns(s.valid_laps)}, {s.setup_name ?? 'setup inconnu'}
                  {s.started_at > 0 ? `, ${DATE.format(s.started_at * 1000)}` : ''}
                </option>
              ))}
            </select>
          </label>
        )}
        <div className={GRID}>
          {field('lap', 'Tour en pneus neufs (s)', 1, 1500, 0.01)}
          {field('wear', 'Perte par tour de pneus (s)', 0, 10, 0.001)}
          {field('perLap', 'Essence par tour (L)', 0.01, 50, 0.01)}
          {field('tank', 'Réservoir (L)', 1, 500, 1)}
          {field('tyreLaps', 'Tours maxi par train', 1, 1000, 1)}
          {field('weight', 'Perte par litre à bord (s)', 0, 1, 0.001)}
        </div>
        <p className="hint mt-2">{wearText(inputs, measures, laps, demo)}</p>
      </section>
      <section>
        <h2 className="h2">Aux stands</h2>
        <div className={GRID}>
          {field('lane', 'Traverser les stands (s)', 0, 300, 1)}
          {field('tyres', 'Changer les pneus (s)', 0, 300, 1)}
          {field('litre', 'Remettre un litre (s)', 0, 10, 0.05)}
          {field('driver', 'Changer de pilote (s)', 0, 600, 1)}
          {field('cold', 'Perte en pneus froids (s)', 0, 30, 0.1)}
        </div>
        <Check on={inputs.together} onChange={(together) => set({ together })}>
          Tout se fait en même temps
        </Check>
        <p className="hint mt-2">
          Assetto Corsa ne donne pas ces temps, qui changent avec la voiture et le circuit. Remplace ces repères par
          ceux que tu mesures en faisant un arrêt d’essai.
        </p>
      </section>
    </>
  )
}

function wearText({ wear, lap }: Inputs, measures: Measures | null, laps: number, demo: boolean): string {
  const pace = measures?.pace
  if (demo && pace && pace.wearMs === null) return 'La démonstration n’use pas ses pneus : la perte par tour est un exemple.'
  if (pace?.wearMs != null)
    return `Usure mesurée sur ${laps} tours : ${num(pace.wearMs / 1000, 3)} s perdue par tour, une fois l’essence retirée. Tour en pneus neufs : ${lapTime(pace.lapMs)}. La perte par litre est un ordre de grandeur.`
  const none = wear ? '' : ' Sans elle, seuls l’essence et le règlement décident des arrêts.'
  if (!pace) return `Roule un stint pour remplir ces cases${lap ? '' : ', ou entre tes propres valeurs'}.${none}`
  return laps < WEAR_LAPS
    ? `Usure pas encore mesurée : il faut un stint d’au moins ${WEAR_LAPS} tours valides, celui-ci en a ${laps}. Le nombre de tours par stint se change dans les Paramètres.${none}`
    : `Usure non mesurable sur ce stint : tes chronos varient plus que les pneus ne s’usent.${none}`
}

function Check({ on, onChange, children }: { on: boolean; onChange: (on: boolean) => void; children: ReactNode }) {
  return (
    <label className="mt-3 flex cursor-pointer items-center gap-2">
      <input type="checkbox" checked={on} onChange={(e) => onChange(e.target.checked)} />
      {children}
    </label>
  )
}
