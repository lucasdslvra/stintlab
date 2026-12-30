import { useEffect, useMemo, useState, type FormEvent } from 'react'
import type uPlot from 'uplot'
import { api, type Setup, type Snapshot, type Stint, type TrackMap } from '../api'
import { AssistantPanel } from '../components/AssistantPanel'
import { Banner, Problem } from '../components/Banner'
import { Legend } from '../components/Curves'
import { Figure, Gauges } from '../components/Gauges'
import { LapStrip } from '../components/LapStrip'
import { TrackView } from '../components/TrackView'
import { Tyres } from '../components/Tyres'
import { delta, LAP_STATUS, lapTime, num, seconds } from '../format'
import { testPlan } from '../plan'
import { real } from '../setup'
import { PLACES, type SpeedTrace } from '../trace'
import { amount } from '../units'

const PLACE = Array.from({ length: PLACES }, (_, i) => i / PLACES)
/** Au-delà, les écarts viennent sans doute du pilote plus que de la voiture. */
const REGULAR_MS = 1000

interface Props {
  snapshot: Snapshot
  map: TrackMap
  trace: SpeedTrace
  onAnalyse: () => void
}

export function Drive({ snapshot, map, trace, onAnalyse }: Props) {
  const { stint, live, session, error } = snapshot
  const setup = useSetup(snapshot.setup)
  return (
    <>
      <StintBanner snapshot={snapshot} onAnalyse={onAnalyse} />
      {error && <Problem>Le dernier tour n’a pas été enregistré : {error}</Problem>}
      <main className="screen">
        <section className="pane">
          <Progress stint={stint} waiting={!session} />
          <Clock snapshot={snapshot} />
          <div className="flex flex-wrap gap-x-7 gap-y-4">
            <div className="min-w-0 flex-[3_1_420px]">
              <TrackView map={map} live={live} />
            </div>
            <div className="min-w-0 flex-[2_1_300px] self-center">
              <Gauges key={session?.car_name} live={live} maxRpm={session?.max_rpm ?? 0} />
            </div>
          </div>
          <LiveSpeed map={map} trace={trace} stint={stint} />
          <Tyres snapshot={snapshot} setup={setup} />
        </section>
        <aside className="sheet">
          <Plan snapshot={snapshot} setup={setup} />
          <AssistantPanel said={snapshot.said} on={snapshot.assistant_on} />
          <section>
            <h2 className="h2">Piste</h2>
            <div className="line">
              <span>Air / piste</span>
              <b>{live ? `${amount('temp', live.air_temp)} / ${amount('temp', live.road_temp)}` : '–'}</b>
            </div>
            <div className="line">
              <span>Adhérence</span>
              <b>{live ? `${num(live.grip * 100)} %` : '–'}</b>
            </div>
            <div className="line">
              <span>Vent</span>
              <b>{live ? amount('speed', live.wind_speed) : '–'}</b>
            </div>
            <div className="line">
              <span>Essence</span>
              <b>{live ? `${num(live.fuel, 1)} L` : '–'}</b>
            </div>
          </section>
          <Regularity stint={stint} />
        </aside>
        <section className="flex-[1_1_100%] border-t border-line px-4 py-3.5">
          <Laps stint={stint} />
        </section>
      </main>
    </>
  )
}

function headline({ connection, stint, session, setup }: Snapshot): [string, string] {
  if (stint.state === 'done') {
    const spread = stint.spread_ms
    return [
      'Stint terminé',
      spread === null
        ? 'Il faut au moins deux tours valides pour juger la régularité.'
        : `${stint.valid} tours valides, ${seconds(spread)} s d’écart. ` +
          (spread <= REGULAR_MS
            ? 'Régularité suffisante pour analyser la voiture.'
            : 'Régularité insuffisante, roule encore avant de changer un réglage.'),
    ]
  }
  if (stint.state === 'paused')
    return ['Acquisition en pause', 'Les tours ne sont plus comptés. Reprends quand tu veux.']
  if (!session)
    return connection === 'waiting'
      ? ['Lance Assetto Corsa et prends la piste', 'StintLab détecte tout seul la voiture, le circuit et tes tours.']
      : ['Prends la piste', 'L’enregistrement commence dès que tu roules.']
  return [
    `Acquisition en cours, ${stint.valid} sur ${stint.target} tours valides`,
    stint.valid === 0 && setup
      ? `Vérifie que « ${setup} » est bien chargé dans le jeu, puis garde le même rythme.`
      : 'Garde le même rythme et le même setup jusqu’à la fin du stint.',
  ]
}

function StintBanner({ snapshot, onAnalyse }: Omit<Props, 'map' | 'trace'>) {
  const { stint, session, demo, game_found } = snapshot
  const [title, text] = headline(snapshot)
  const running = stint.state === 'running'
  return (
    <Banner
      title={title}
      text={
        <>
          {text}
          {!game_found && !demo && <GameFolder />}
        </>
      }
    >
      {demo && (
        <button className="btn-outline" onClick={() => void api.setDemo(false)}>
          Quitter la démo
        </button>
      )}
      {!demo && !session && (
        <button className="btn-outline" onClick={() => void api.setDemo(true)}>
          Voir une démo
        </button>
      )}
      {session && stint.state !== 'done' && (
        <>
          <button className="btn-outline" onClick={() => void api.stint(running ? 'pause' : 'resume')}>
            {running ? 'Pause' : 'Reprendre'}
          </button>
          <button className="btn" onClick={() => void api.stint('finish')}>
            Terminer le stint
          </button>
        </>
      )}
      {session && stint.state === 'done' && (
        <>
          <button className="btn-outline" onClick={() => void api.stint('new')}>
            Nouveau stint
          </button>
          {stint.valid > 0 && (
            <button className="btn" onClick={onAnalyse}>
              Analyser ces tours
            </button>
          )}
        </>
      )}
    </Banner>
  )
}

/** Affiché seulement si le jeu n'est dans aucune bibliothèque Steam. */
function GameFolder() {
  const [path, setPath] = useState('')
  const [problem, setProblem] = useState('')
  const submit = (e: FormEvent) => {
    e.preventDefault()
    api.setGameDir(path).then(() => setProblem(''), (reason) => setProblem(String(reason)))
  }
  return (
    <form onSubmit={submit} className="mt-3 max-w-2xl">
      <label className="font-medium text-ink" htmlFor="game-dir">
        Dossier d’Assetto Corsa introuvable. Colle son chemin pour afficher les noms et les tracés :
      </label>
      <div className="mt-1.5 flex gap-2">
        <input
          id="game-dir"
          value={path}
          onChange={(e) => setPath(e.target.value)}
          placeholder="D:\SteamLibrary\steamapps\common\assettocorsa"
          className="field min-w-0 flex-1 text-ink"
        />
        <button className="btn-outline">Valider</button>
      </div>
      {problem && <p role="alert" className="mt-1.5 text-loss-ink">{problem}</p>}
    </form>
  )
}

const STEP = {
  done: { mark: '✓', className: 'border-transparent bg-good-soft text-good-ink' },
  now: { mark: null, className: 'border-accent bg-accent text-white' },
  next: { mark: null, className: 'border-edge text-muted' },
}

/** Écart d'essence qu'un tour de sortie n'explique pas, en litres. */
const FUEL_GAP = 1.5

/** Le setup déclaré pour ce stint, `null` s'il est inconnu. */
function useSetup(name: string | null): Setup | null {
  const [setup, setSetup] = useState<Setup | null>(null)
  useEffect(() => {
    let current = true
    const read = async () => {
      const { active } = await api.garage()
      return active?.name === name ? await api.setup(active) : null
    }
    read().then(
      (s) => current && setSetup(s),
      () => current && setSetup(null),
    )
    return () => {
      current = false
    }
  }, [name])
  return setup
}

/**
 * Le jeu ne dit pas quel setup est chargé. Seule l'essence au départ des
 * stands peut trahir un oubli.
 */
function fuelGap({ setup: name, stint, live }: Snapshot, setup: Setup | null): [expected: number, found: number] | null {
  const fuel = setup?.settings.find((s) => s.kind === 'fuel')
  if (!name || !fuel || !setup?.limits_known || stint.fuel_start === null) return null
  const expected = real(fuel, fuel.value)
  const fromPits = stint.laps[0] ? stint.laps[0].status === 'out_lap' : (live?.in_pit ?? false)
  if (!fromPits) return null
  return Math.abs(stint.fuel_start - expected) > FUEL_GAP ? [expected, stint.fuel_start] : null
}

function Plan({ snapshot, setup }: { snapshot: Snapshot; setup: Setup | null }) {
  const gap = fuelGap(snapshot, setup)
  return (
    <section>
      <h2 className="h2 mb-2.5">Plan de cette sortie</h2>
      <ol className="flex flex-col gap-2">
        {testPlan(snapshot).map(({ text, state }, i) => (
          <li key={text} aria-current={state === 'now' ? 'step' : undefined} className="flex items-start gap-2.5">
            <span
              aria-hidden
              className={`grid size-5 shrink-0 place-items-center rounded-[3px] border text-sm leading-none font-medium ${STEP[state].className}`}
            >
              {STEP[state].mark ?? i + 1}
            </span>
            <span className={state === 'now' ? 'font-medium' : state === 'done' ? 'text-muted' : ''}>
              {text}
              {state === 'done' && <span className="sr-only"> (fait)</span>}
            </span>
          </li>
        ))}
      </ol>
      {gap && (
        <p role="alert" className="alert mt-3">
          « {snapshot.setup} » prévoit {num(gap[0])} L, il y en avait {num(gap[1])} au départ. Vérifie qu’il est bien
          chargé dans le jeu, sinon les conseils viseront le mauvais setup.
        </p>
      )}
    </section>
  )
}

function Progress({ stint, waiting }: { stint: Stint; waiting: boolean }) {
  const state = waiting ? 'En attente' : { running: 'Stint en cours', paused: 'En pause', done: 'Stint terminé' }[stint.state]
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
      <div className="flex items-center gap-4">
        <span className="tag tag-solid">{state}</span>
        {stint.fuel_start !== null && <span>{num(stint.fuel_start)} L au départ</span>}
      </div>
      <div className="flex items-center gap-4">
        <b>
          {stint.valid} {stint.valid > 1 ? 'tours valides' : 'tour valide'} sur {stint.target}
        </b>
        <span className="flex gap-0.75" aria-hidden>
          {Array.from({ length: stint.target }, (_, i) => (
            <i key={i} className={`h-1.5 w-6.5 ${i < stint.valid ? 'bg-good' : 'bg-edge'}`} />
          ))}
        </span>
      </div>
    </div>
  )
}

const CELL = 'min-w-28 flex-auto border-r border-line px-4.5 py-2 last:border-r-0'

function Clock({ snapshot: { stint, live } }: { snapshot: Snapshot }) {
  const running = live !== null && stint.state === 'running'
  const done = stint.sectors.reduce((a, b) => a + b, 0)
  const sector = (i: number) => {
    const time = stint.sectors[i]
    if (time !== undefined) return seconds(time)
    return running && i === stint.sectors.length ? num((live.current_ms - done) / 1000, 1) : '–'
  }
  return (
    <div className="flex flex-wrap rounded-[3px] border border-line bg-panel">
      <div className={CELL}>
        <div className="hint">
          {stint.state === 'done' ? 'Meilleur tour du stint' : `Tour ${stint.current_lap} en cours`}
        </div>
        <div className="min-w-38 text-[32px] leading-[1.1] font-medium tabular-nums">
          {stint.state === 'done'
            ? stint.best_ms === null ? '–' : lapTime(stint.best_ms)
            : running ? lapTime(live.current_ms) : '0:00,000'}
        </div>
      </div>
      <Figure
        label="Écart au meilleur"
        value={stint.delta_ms === null ? '–' : delta(stint.delta_ms)}
        unit="s"
        className={CELL}
      />
      {[0, 1, 2].map((i) => (
        <Figure key={i} label={`Secteur ${i + 1}`} value={sector(i)} className={CELL} />
      ))}
    </div>
  )
}

/** La vitesse du tour en cours, par-dessus celle du meilleur tour du stint. */
function LiveSpeed({ map, trace, stint }: { map: TrackMap; trace: SpeedTrace; stint: Stint }) {
  const { current, best } = trace
  const lanes = useMemo(
    () => best && [{ label: 'Vitesse', data: [PLACE, current, best.speeds] as uPlot.AlignedData, height: 110 }],
    [current, best],
  )
  const corners = useMemo(
    // Une portion peut traverser la ligne.
    () => map.sections.map(({ name, start, end }) => ({ label: name, at: start <= end ? (start + end) / 2 : ((start + end + 1) / 2) % 1 })),
    [map],
  )
  if (!lanes || stint.best_ms === null || stint.state === 'done') return null
  return (
    <div>
      <div className="heading mb-2">
        <h2>Vitesse, tour en cours</h2>
        <span className="flex gap-5 text-sm text-muted">
          <Legend color="bg-lap" text={`Tour ${stint.current_lap}`} />
          <Legend color="bg-reference" text={`Meilleur tour, ${lapTime(stint.best_ms)}`} />
        </span>
      </div>
      <LapStrip lanes={lanes} corners={corners} />
    </div>
  )
}

function Laps({ stint }: { stint: Stint }) {
  return (
    <div>
      <h2 className="h2">Tours du stint</h2>
      {stint.laps.length === 0 ? (
        <p className="hint mt-2">Tes tours s’afficheront ici dès que tu auras passé la ligne.</p>
      ) : (
        <table className="table">
          <thead>
            <tr>
              {['Tour', 'Chrono', 'S1', 'S2', 'S3', 'Statut'].map((h) => <th key={h}>{h}</th>)}
            </tr>
          </thead>
          <tbody>
            {stint.laps.map((lap) => (
              <tr key={lap.number}>
                <td className="font-medium">{lap.number}</td>
                <td className="font-medium">{lapTime(lap.time_ms)}</td>
                {[0, 1, 2].map((i) => (
                  <td key={i}>{lap.sectors[i] === undefined ? '–' : seconds(lap.sectors[i])}</td>
                ))}
                <td>
                  <span className={`tag ${LAP_STATUS[lap.status].className}`}>
                    {LAP_STATUS[lap.status].label}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  )
}

function Regularity({ stint }: { stint: Stint }) {
  const { best_ms: best, spread_ms: spread } = stint
  const valid = stint.laps.filter((l) => l.status === 'valid')
  return (
    <section>
      <h2 className="h2 mb-2.5">Régularité</h2>
      <div
        className="flex h-28 items-end gap-2.5 border-b border-edge"
        role="img"
        aria-label="Écart de chaque tour valide au meilleur"
      >
        {best !== null &&
          valid.map((lap) => {
            const gap = lap.time_ms - best
            return (
              <div key={lap.number} className="flex-1 text-center text-sm text-muted tabular-nums">
                {gap === 0 ? 'meilleur' : `+${num(gap / 1000, 2)}`}
                <div
                  className={`mx-auto mt-0.75 max-w-11 ${gap === 0 ? 'bg-good' : 'bg-dim'}`}
                  style={{ height: 6 + (spread ? (gap / spread) * 70 : 0) }}
                />
              </div>
            )
          })}
      </div>
      <p className="mt-3">
        {spread === null ? (
          'L’écart s’affichera après deux tours valides.'
        ) : (
          <>
            <b>{seconds(spread)} s</b> entre le meilleur et le moins bon tour valide. L’analyse vise la
            voiture sous 1 s d’écart.
          </>
        )}
      </p>
    </section>
  )
}
