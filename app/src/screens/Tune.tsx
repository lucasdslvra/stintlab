import { useCallback, useEffect, useMemo, useState, type FormEvent } from 'react'
import {
  api, type Advice, type Garage, type Setting, type Setup, type SetupRef, type Snapshot,
  type StintAnalysis, type Trial,
} from '../api'
import { Banner, Problem } from '../components/Banner'
import { Car } from '../components/Car'
import { Changes } from '../components/Changes'
import { Dialog } from '../components/Dialog'
import { RacePlanner } from '../components/RacePlanner'
import { lapTime } from '../format'
import { hasTrade, helpFor } from '../help'
import { coldPressures, missing, unready, UNREADY, WHEELS } from '../pressures'
import {
  controls, differences, effect, GROUPS, nextName, realValue, sameSetup, settingUnit, showPair, stepped, target,
  withUnit, type Control,
} from '../setup'
import { tuningWindow, type Spot } from '../trials'
import { amount, inUnit, tempGap, unit } from '../units'
import { ALIKE_C } from '../weather'

/** Au-delà, on ne sait plus quel changement a marché. */
const ADVISED = 2
const PRESSURE_TOLERANCE = 0.7

interface Loaded {
  garage: Garage
  active: SetupRef
  setup: Setup
  /** Dernier stint roulé avec ce setup, s'il y en a un. */
  stint: StintAnalysis | null
  /** Les réglages de la voiture pendant ce stint. */
  used: Record<string, number>
  /** Tous les stints de cette voiture ici. */
  trials: Trial[]
}

type State = { step: 'loading' } | { step: 'empty'; message: string } | ({ step: 'ready' } & Loaded)

async function load(): Promise<State> {
  const garage = await api.garage()
  const active = garage.active
  if (!active)
    return {
      step: 'empty',
      message: `Aucun setup trouvé pour la ${garage.car_name}. Dans le menu setup du jeu, enregistre celui que tu utilises, puis reviens ici.`,
    }
  const [setup, trials] = await Promise.all([api.setup(active), api.trials()])
  const last = trials.find((s) => s.setup_name === active.name)
  // Sans analyse possible, on règle quand même à la main.
  const stint = last ? await api.analyse(last.id).catch(() => null) : null
  return { step: 'ready', garage, active, setup, stint, used: last?.values ?? {}, trials }
}

interface Props {
  snapshot: Snapshot
  onDrive: () => void
}

export function Tune({ snapshot, onDrive }: Props) {
  const [state, setState] = useState<State>({ step: 'loading' })
  const [version, setVersion] = useState(0)
  // Un tour de plus peut changer les conseils, un autre setup change tout.
  const laps = snapshot.stint.valid
  useEffect(() => {
    let current = true
    load().then(
      (s) => current && setState(s),
      (reason) => current && setState({ step: 'empty', message: String(reason) }),
    )
    return () => {
      current = false
    }
  }, [laps, snapshot.setup, version])

  if (state.step === 'loading') return <p className="hint px-8 py-6" role="status">Lecture du setup…</p>
  if (state.step === 'empty')
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Pas encore de setup à régler</h1>
        <p className="hint mt-1.5 max-w-2xl">{state.message}</p>
        <button className="btn mt-4" onClick={() => setVersion(version + 1)}>
          Vérifier à nouveau
        </button>
      </main>
    )
  // Un autre setup repart sans les changements en cours.
  const road = snapshot.live?.road_temp ?? null
  return <Editor key={`${state.active.track}/${state.active.name}`} {...state} {...{ road, onDrive }} />
}

interface EditorProps extends Loaded {
  /** Température de la piste en ce moment, en °C. */
  road: number | null
  onDrive: () => void
}

function Editor({ garage, active, setup, stint, used, trials, road, onDrive }: EditorProps) {
  const [values, setValues] = useState<Record<string, number>>({})
  const [group, setGroup] = useState('tyres')
  const [asking, setAsking] = useState(false)
  const [later, setLater] = useState<string[]>([])

  const valueOf = useCallback((s: Setting) => values[s.id] ?? s.value, [values])
  const change = useCallback(
    (next: Record<string, number>) => setValues((before) => ({ ...before, ...next })),
    [],
  )
  const changes = useMemo(() => differences(setup.settings, (id) => values[id]), [setup, values])
  const all = useMemo(() => controls(setup.settings), [setup])
  const groups = GROUPS.map((g) => ({ ...g, controls: all.filter((c) => g.kinds.includes(c.kind)) })).filter(
    // Le calcul de course sert même si l'essence ne se règle pas.
    (g) => g.controls.length > 0 || g.id === 'fuel',
  )
  const open = groups.find((g) => g.id === group) ?? groups[0]
  const count = changes.length

  return (
    <>
      <Banner
        title={!setup.limits_known ? 'Réglages à faire dans le jeu.' : count === 0 ? 'Aucun réglage modifié.' : count === 1 ? 'Un réglage modifié.' : `${count} réglages modifiés.`}
        text={
          !setup.limits_known
            ? 'Sur cette voiture, tu fais les réglages dans le jeu et StintLab te dit lesquels.'
            : count > ADVISED
            ? 'Au-delà de deux changements, difficile de savoir lequel a marché.'
            : `Tu pars de « ${active.name} ». Ce fichier ne sera pas modifié.`
        }
      >
        {count > 0 && (
          <button className="btn-outline" onClick={() => setValues({})}>
            Tout remettre
          </button>
        )}
        {setup.limits_known && (
          <button className="btn disabled:cursor-default disabled:opacity-40" disabled={count === 0} onClick={() => setAsking(true)}>
            Créer le setup et rouler
          </button>
        )}
      </Banner>
      {!setup.limits_known && (
        <p className="border-b-2 border-ink px-8 py-3">
          <b>Limites inconnues.</b> Les données de cette voiture manquent ou sont protégées par son auteur. Pour ne pas
          écrire une valeur impossible, StintLab ne modifie rien ici : change le réglage dans le menu setup du jeu,
          enregistre-le sous un nouveau nom, puis choisis-le dans l’écran Setups.
        </p>
      )}
      <main className="flex flex-wrap">
        <section className="flex min-w-0 flex-[999_1_620px] flex-col gap-5 px-8 py-6">
          <div role="group" aria-label="Familles de réglages" className="flex flex-wrap gap-2">
            {groups.map((g) => {
              const touched = g.controls.filter((c) => changes.some((d) => d.key === c.key)).length
              return (
                <button key={g.id} className="chip gap-2" aria-pressed={g === open} onClick={() => setGroup(g.id)}>
                  {g.label}
                  {touched > 0 && <span className="rounded-full bg-accent px-2 text-sm text-ink">{touched}</span>}
                </button>
              )
            })}
          </div>
          <div>
            {open?.controls.map((c) => (
              <ControlRow key={c.key} control={c} valueOf={valueOf} onChange={change} spots={tuningWindow(trials, c)} />
            ))}
          </div>
          {open?.id === 'fuel' && (
            <RacePlanner stint={stint} fuel={setup.settings.find((s) => s.kind === 'fuel')} onFuel={change} />
          )}
          <Tyres stint={stint} />
          <PitPressures
            {...{ stint, used, road, valueOf }}
            settings={setup.settings}
            onApply={change}
          />
        </section>
        <aside className="flex min-w-0 flex-[1_1_380px] flex-col gap-4 bg-mist px-8 py-6">
          <Advices
            {...{ stint, active, valueOf, later, count }}
            settings={setup.settings}
            onApply={(a) => {
              change(Object.fromEntries(a.changes.map((c) => [c.id, c.to])))
              const id = setup.settings.find((s) => s.id === a.changes[0]?.id)?.kind
              setGroup(GROUPS.find((g) => id && g.kinds.includes(id))?.id ?? group)
            }}
            onUndo={(a) => change(Object.fromEntries(a.changes.map((c) => [c.id, c.from])))}
            onLater={(key, on) => setLater(on ? [...later, key] : later.filter((k) => k !== key))}
          />
        </aside>
      </main>
      {asking && (
        <Create
          garage={garage}
          base={active}
          values={values}
          changes={changes}
          onClose={() => setAsking(false)}
          onDone={onDrive}
        />
      )}
    </>
  )
}

interface RowProps {
  control: Control
  valueOf: (s: Setting) => number
  onChange: (values: Record<string, number>) => void
  /** Rythme obtenu avec les valeurs déjà essayées. */
  spots: Spot[]
}

function ControlRow({ control: { name, kind, settings }, valueOf, onChange, spots }: RowProps) {
  const [open, setOpen] = useState(false)
  const first = settings[0]!
  const { range } = first
  const changed = settings.some((s) => valueOf(s) !== s.value)
  const unit = settingUnit(first)
  const real = realValue(first, valueOf(first))
  const move = (steps: number) =>
    onChange(Object.fromEntries(settings.map((s) => [s.id, stepped(s, valueOf(s), steps)])))
  const blocked = (steps: number) => !range || settings.every((s) => stepped(s, valueOf(s), steps) === valueOf(s))
  const place = (value: number) =>
    range && range.max > range.min ? `${((value - range.min) / (range.max - range.min)) * 100}%` : '0%'
  const text = showPair(settings, valueOf)
  const help = helpFor(kind, first.axle)
  const fast = spots.filter((s) => s.best).map((s) => s.value)
  const [low, high] = [Math.min(...fast), Math.max(...fast)]
  const zone = [...new Set([low, high])].map((v) => showPair([first], () => v)).join(' à ')
  return (
    <div
      className={`grid grid-cols-[minmax(150px,240px)_auto_minmax(120px,1fr)] items-center gap-x-6 border-t-2 border-ink px-2 py-3 ${changed ? 'bg-accent' : ''}`}
    >
      <div>
        <div className="flex items-center gap-2 font-bold">
          {name}
          {help && (
            <button
              className="grid size-6 shrink-0 place-items-center rounded-full border-2 border-ink bg-white text-sm aria-expanded:bg-ink aria-expanded:text-white"
              aria-expanded={open}
              aria-label={`Que fait ce réglage ? ${name}`}
              title="Que fait ce réglage ?"
              onClick={() => setOpen(!open)}
            >
              ?
            </button>
          )}
        </div>
        <div className={`text-sm ${changed ? '' : 'text-muted'}`}>
          {changed ? `était à ${showPair(settings, (s) => s.value)}` : real ? `${unit}, vaut ${real}` : unit}
        </div>
      </div>
      <div className="flex items-center gap-2">
        <button className="chip text-xl disabled:opacity-35" aria-label={`Baisser : ${name}`} disabled={blocked(-1)} onClick={() => move(-1)}>
          −
        </button>
        <output className="min-w-24 text-center text-xl font-extrabold tabular-nums">{text}</output>
        <button className="chip text-xl disabled:opacity-35" aria-label={`Monter : ${name}`} disabled={blocked(1)} onClick={() => move(1)}>
          +
        </button>
      </div>
      {range ? (
        <div>
          <input
            type="range"
            min={range.min}
            max={range.max}
            step={range.step}
            value={valueOf(first)}
            aria-label={name}
            aria-valuetext={text}
            onChange={(e) => {
              // Les deux roues bougent d'autant, leur écart reste le même.
              move(Math.round((Number(e.target.value) - valueOf(first)) / range.step))
            }}
            className="block w-full accent-ink"
          />
          <div className="relative flex justify-between text-sm text-muted tabular-nums">
            <span>{showPair([first], () => range.min)}</span>
            {changed && (
              <span aria-hidden className="absolute -top-5 size-2 -translate-x-1/2 rounded-full bg-link" style={{ left: place(first.value) }} />
            )}
            <span>{showPair([first], () => range.max)}</span>
          </div>
          {fast.length > 0 && (
            <div className="relative h-1.5" aria-hidden>
              <span
                className="absolute inset-y-0 min-w-2 -translate-x-1 rounded-full bg-link"
                style={{ left: place(low), width: `calc(${place(high)} - ${place(low)} + 8px)` }}
              />
            </div>
          )}
        </div>
      ) : (
        <span className="hint">Limites inconnues</span>
      )}
      {fast.length > 0 && (
        <p className={`col-span-3 mt-1.5 text-sm ${changed ? '' : 'text-link'}`}>
          Tu es le plus rapide {fast.length > 1 ? 'entre' : 'avec'} {fast.length > 1 ? zone.replace(' à ', ' et ') : zone}
          {!open && ', d’après tes essais ici'}.
        </p>
      )}
      {open && help && (
        <div className="col-span-3 mt-3 rounded bg-mist p-4">
          <p>{help.what}</p>
          {hasTrade(help) && (
            <div className="mt-3 grid grid-cols-2 gap-5">
              {([help.up, help.down] as const).map(([gain, cost], i) => (
                <div key={i}>
                  <h4 className="font-bold">{help.labels?.[i] ?? (i === 0 ? 'Si tu montes' : 'Si tu baisses')}</h4>
                  <p>Tu gagnes : {gain.charAt(0).toLowerCase() + gain.slice(1)}</p>
                  <p>Tu perds : {cost.charAt(0).toLowerCase() + cost.slice(1)}</p>
                </div>
              ))}
            </div>
          )}
          {spots.length > 0 && <Tried spots={spots} setting={first} />}
        </div>
      )}
    </div>
  )
}

function Tried({ spots, setting }: { spots: Spot[]; setting: Setting }) {
  return (
    <div className="mt-4">
      <h4 className="font-bold">Tes essais ici</h4>
      <ul className="mt-1.5 flex flex-wrap gap-2">
        {spots.map((s) => (
          <li key={s.value} className={`tag ${s.best ? 'bg-link text-white' : 'bg-white'}`}>
            {showPair([setting], () => s.value)} : {lapTime(s.ms)}
            {s.stints > 1 && ` (${s.stints} stints)`}
          </li>
        ))}
      </ul>
      <p className="hint mt-1.5">Temps moyen de tes tours valides. Seuls les essais dans des conditions proches comptent. D’autres réglages
        ont pu changer en même temps : vérifie avec un essai A/B/A.</p>
    </div>
  )
}

const CONFIDENCE: Record<Advice['confidence'], { label: string; why: string }> = {
  high: { label: 'Sûr', why: 'Le défaut revient tour après tour et c’est le réglage le plus direct pour le corriger.' },
  medium: { label: 'Probable', why: 'Le défaut est mesuré, mais seul un essai dira si ce réglage est le bon.' },
  low: { label: 'À vérifier', why: 'La mesure ou la régularité ne suffisent pas pour en être certain. Refais un stint régulier avant de conclure.' },
}

function Tyres({ stint }: { stint: StintAnalysis | null }) {
  const tyres = stint?.analysis?.tyres
  if (!tyres) return null
  const ideal = stint.ideal_pressure
  const wheel = (i: number) => {
    const t = tyres[i]!
    const goal = ideal && (i < 2 ? ideal.front : ideal.rear)
    const gap = goal === null ? 0 : t.pressure - goal
    const off = Math.abs(gap) >= PRESSURE_TOLERANCE
    return (
      <div className={i % 2 === 0 ? 'text-right' : ''}>
        <div className="text-sm">{WHEELS[i]}</div>
        <div className="tabular-nums">
          <span className="text-[23px] font-extrabold">{inUnit('pressure', t.pressure)}</span> {unit('pressure')}
        </div>
        <div className="hint tabular-nums">
          {inUnit('temp', t.inner)} / {inUnit('temp', t.middle)} / {amount('temp', t.outer)}
        </div>
        {goal !== null && (
          <span className={`tag mt-1 ${off ? 'bg-accent' : ''}`}>
            {off ? (gap > 0 ? 'trop gonflé' : 'pas assez gonflé') : 'dans la cible'}
          </span>
        )}
      </div>
    )
  }
  return (
    <section className="border-t-2 border-ink pt-5">
      <h2 className="h2 mb-3">Pneus du dernier stint, à chaud</h2>
      <div className="mx-auto grid max-w-xl grid-cols-[1fr_auto_1fr] gap-5">
        <div className="flex flex-col justify-between">{[0, 2].map((i) => <div key={i}>{wheel(i)}</div>)}</div>
        <Car />
        <div className="flex flex-col justify-between">{[1, 3].map((i) => <div key={i}>{wheel(i)}</div>)}</div>
      </div>
      <p className="hint mt-3 text-center">
        {ideal ? `Cible : ${amount('pressure', ideal.front)} à l’avant, ${inUnit('pressure', ideal.rear)} à l’arrière. ` : ''}
        Températures : intérieur / milieu / extérieur.
      </p>
    </section>
  )
}

interface PitPressuresProps {
  stint: StintAnalysis | null
  settings: Setting[]
  /** Les réglages de la voiture pendant ce stint. */
  used: Record<string, number>
  valueOf: (s: Setting) => number
  road: number | null
  onApply: (next: Record<string, number>) => void
}

/** La pression à froid qui donne la bonne pression à chaud. */
function PitPressures({ stint, settings, used, valueOf, road, onApply }: PitPressuresProps) {
  const analysis = stint?.analysis
  if (!analysis) return null
  const ideal = stint.ideal_pressure
  const blocked = unready(analysis, ideal)
  const cold = !blocked && ideal ? coldPressures(missing(analysis, ideal), settings, used) : null
  const tested = analysis.road_temp
  return (
    <section className="border-t-2 border-ink pt-5">
      <h2 className="h2 mb-2">Pression à mettre au stand</h2>
      {!cold ? (
        <p>
          {blocked
            ? UNREADY[blocked]
            : 'Les limites de pression de cette voiture ou le setup de ce stint sont inconnus : impossible de donner une valeur sûre.'}
        </p>
      ) : (
        <>
          <div className="grid grid-cols-2 gap-x-8">
            {cold.map(({ setting, from, to, short }, i) => (
              <div key={WHEELS[i]} className="line">
                <span>
                  {WHEELS[i]}
                  {short && <span className="hint block">au bout du réglage</span>}
                </span>
                <span className="tabular-nums">
                  {to === from ? 'garde ' : `${showPair([setting], () => from)}, mets `}
                  <b>{withUnit(setting, to)}</b>
                </span>
              </div>
            ))}
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-3">
            {cold.every(({ setting, to }) => valueOf(setting) === to) ? (
              <b>Ces pressions sont en place.</b>
            ) : (
              <button className="btn-outline" onClick={() => onApply(Object.fromEntries(cold.map((c) => [c.setting.id, c.to])))}>
                Appliquer aux quatre pneus
              </button>
            )}
          </div>
          <p className="hint mt-3">
            Calculé pour une piste à {amount('temp', tested)}, comme pendant ce stint.
            {road !== null && Math.abs(road - tested) > ALIKE_C
              ? ` Elle est à ${amount('temp', road)} en ce moment : refais un stint avant de t’y fier.`
              : ` Si elle change de plus de ${tempGap(ALIKE_C)}, refais un stint.`}
          </p>
        </>
      )}
    </section>
  )
}

interface AdvicesProps {
  stint: StintAnalysis | null
  active: SetupRef
  settings: Setting[]
  valueOf: (s: Setting) => number
  later: string[]
  count: number
  onApply: (advice: Advice) => void
  onUndo: (advice: Advice) => void
  onLater: (key: string, on: boolean) => void
}

/** Sans les limites de la voiture, le pilote compte les crans dans le jeu. */
const inGame = ({ kind, up }: Advice['move']) =>
  kind === 'camber' ? `un cran ${up ? 'vers 0' : 'plus négatif'}` : `un cran de ${up ? 'plus' : 'moins'}`

const keyOf = ({ move }: Advice) => `${move.kind}/${move.axle}`

function Advices({ stint, active, settings, valueOf, later, count, onApply, onUndo, onLater }: AdvicesProps) {
  const analysis = stint?.analysis
  const heading = <h2 className="h2">Conseils</h2>
  if (!analysis || !sameSetup(stint.setup, active))
    return (
      <>
        {heading}
        <p>
          Roule au moins trois tours valides avec « {active.name} » pour recevoir des conseils. En attendant, tu peux
          régler à la main.
        </p>
      </>
    )
  // Le setup a pu être modifié dans le jeu depuis ce stint.
  const fits = (a: Advice) => a.changes.every((c) => settings.find((s) => s.id === c.id)?.value === c.from)
  const usable = stint.advice.filter(fits)
  const fresh = usable.filter((a) => !a.tried)
  const main = fresh.filter((a) => !later.includes(keyOf(a))).slice(0, ADVISED)
  const aside = fresh.filter((a) => later.includes(keyOf(a)))
  const others = fresh.filter((a) => !main.includes(a) && !aside.includes(a)).slice(0, 3)
  const tried = usable.filter((a) => a.tried)
  const applied = (a: Advice) =>
    a.changes.length > 0 &&
    a.changes.every((c) => {
      const s = settings.find((x) => x.id === c.id)
      return s !== undefined && valueOf(s) === c.to
    })
  const describe = (a: Advice) => {
    if (a.changes.length === 0) return inGame(a.move)
    return differences(settings, (id) => a.changes.find((c) => c.id === id)?.to)
      .map((d) => `${d.from} → ${d.to}`)
      .join(', ')
  }
  return (
    <>
      <div className="flex items-center justify-between gap-3">
        {heading}
        {settings.some((s) => s.range) && (
          <span className={`tag ${count > ADVISED ? 'bg-ink text-white' : ''}`}>
            {count} sur {ADVISED} conseillés
          </span>
        )}
      </div>
      {main.length === 0 && (
        <p>
          {analysis.laps.length < 3
            ? 'Il faut au moins trois tours valides pour séparer la voiture du pilotage.'
            : 'Rien ne revient assez souvent pour accuser le setup. Travaille ta régularité, ou essaie à la main.'}
        </p>
      )}
      {main.map((a) => {
        const { title, why, cost } = effect(a.move)
        const on = applied(a)
        return (
          <article key={keyOf(a)} className="border-t-2 border-ink pt-3">
            <div className="flex items-baseline justify-between gap-3">
              <h3 className="text-lg font-extrabold">{title}</h3>
              <b className="tag bg-accent">{describe(a)}</b>
            </div>
            <p className="mt-1.5">{why}</p>
            <p className="mt-1.5">
              <b className={`tag mr-1.5 ${a.confidence === 'high' ? 'bg-ink text-white' : ''}`}>{CONFIDENCE[a.confidence].label}</b>
              {a.reason.type === 'pressure' && a.confidence === 'high'
                ? 'La pression idéale vient des données de la voiture.'
                : CONFIDENCE[a.confidence].why}
            </p>
            <p className="hint mt-1.5">
              Visé : {target(a, analysis.corners)}. {cost && `Contrepartie : ${cost.charAt(0).toLowerCase()}${cost.slice(1)}`}
            </p>
            <div className="mt-3 flex flex-wrap gap-2.5">
              {on ? (
                <>
                  <span className="self-center font-bold">Appliqué</span>
                  <button className="btn-outline" onClick={() => onUndo(a)}>
                    Annuler
                  </button>
                </>
              ) : (
                <>
                  {a.changes.length > 0 && (
                    <button className="btn" onClick={() => onApply(a)}>
                      Appliquer
                    </button>
                  )}
                  <button className="btn-outline" onClick={() => onLater(keyOf(a), true)}>
                    Pas maintenant
                  </button>
                </>
              )}
            </div>
          </article>
        )
      })}
      {others.length > 0 && (
        <section className="border-t-2 border-ink pt-3">
          <h3 className="font-bold">Autres pistes, si ça ne suffit pas</h3>
          <ul className="mt-1.5">
            {others.map((a) => (
              <li key={keyOf(a)} className="flex items-center justify-between gap-3 py-1.5">
                <span>
                  {effect(a.move).title}
                  <span className="hint block">
                    {describe(a)}, {CONFIDENCE[a.confidence].label.toLowerCase()}
                  </span>
                </span>
                {a.changes.length > 0 && (
                  <button className="chip" onClick={() => (applied(a) ? onUndo(a) : onApply(a))}>
                    {applied(a) ? 'Annuler' : 'Essayer'}
                  </button>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
      {aside.map((a) => (
        <p key={keyOf(a)} className="flex items-center justify-between gap-3 border-t-2 border-ink pt-3">
          <span className="text-muted">{effect(a.move).title}, mis de côté</span>
          <button className="chip" onClick={() => onLater(keyOf(a), false)}>
            Revoir
          </button>
        </p>
      ))}
      {tried.length > 0 && (
        <p className="hint border-t-2 border-ink pt-3">
          Déjà essayé sans succès ici : {tried.map((a) => effect(a.move).title.toLowerCase()).join(', ')}.
        </p>
      )}
    </>
  )
}

interface CreateProps {
  garage: Garage
  base: SetupRef
  values: Record<string, number>
  changes: ReturnType<typeof differences>
  onClose: () => void
  onDone: () => void
}

function Create({ garage, base, values, changes, onClose, onDone }: CreateProps) {
  const [name, setName] = useState(() => nextName(garage))
  const [problem, setProblem] = useState('')
  const submit = async (e: FormEvent) => {
    e.preventDefault()
    try {
      await api.useSetup(await api.createSetup(base, name.trim(), Object.entries(values)))
      onDone()
    } catch (reason) {
      setProblem(String(reason))
    }
  }
  return (
    <Dialog title="Créer le setup" onClose={onClose}>
      <form onSubmit={submit} className="flex flex-col gap-4">
        <label className="font-semibold">
          Nom
          <input className="field mt-1.5" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
        </label>
        <div>
          <h3 className="mb-1.5 font-semibold">Ce qui change par rapport à « {base.name} »</h3>
          <Changes list={changes} empty="Aucun réglage modifié." />
        </div>
        <p className="hint">
          Un nouveau fichier est créé pour la {garage.car_name}, circuit {garage.track_name}. Charge-le ensuite dans le
          menu setup du jeu : StintLab ne peut pas le faire à ta place.
        </p>
        {problem && <Problem>{problem}</Problem>}
        <div className="flex gap-2.5">
          <button className="btn">Créer le fichier</button>
          <button type="button" className="btn-outline" onClick={onClose}>
            Annuler
          </button>
        </div>
      </form>
    </Dialog>
  )
}
