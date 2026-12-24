import { useEffect, useMemo, useState } from 'react'
import { api, type Analysis, type IdealPressure, type Snapshot, type StintComparison, type StintRow, type Trial } from '../api'
import { cornerGains, doubts, gain, summary } from '../compare'
import { Banner, Problem } from '../components/Banner'
import { Changes } from '../components/Changes'
import { CircuitMap } from '../components/CircuitMap'
import { Curves } from '../components/Curves'
import { BEHAVIOUR, cornerName, DATE, delta, lapTime, num, seconds } from '../format'
import { WHEELS } from '../pressures'
import { differences, sameSetup, valuesOf } from '../setup'
import { check, firstPair, MIN_LAPS, type Check } from '../trials'
import { amount, inUnit } from '../units'
import { gripKnown, weatherGaps } from '../weather'

/** Écart à partir duquel un virage est coloré. */
const VISIBLE_MS = 20
const TOO_SHORT = `Il faut ${MIN_LAPS} tours valides dans chaque stint pour le dire.`
const TOO_DIFFERENT = 'Les conditions ont trop changé pour le dire.'

interface Props {
  snapshot: Snapshot
  onDrive: () => void
  onTune: () => void
}

export function Compare({ snapshot, onDrive, onTune }: Props) {
  const [stints, setStints] = useState<Trial[] | null>(null)
  const [chosen, setChosen] = useState<{ before?: number; after?: number }>({})
  const [result, setResult] = useState<StintComparison | null>(null)
  const [problem, setProblem] = useState('')
  const laps = snapshot.stint.valid

  useEffect(() => {
    let current = true
    api.trials().then(
      (rows) => current && setStints(rows),
      (reason) => {
        if (!current) return
        setStints([])
        setProblem(String(reason))
      },
    )
    return () => {
      current = false
    }
  }, [laps])

  const [firstBefore, firstAfter] = firstPair(stints ?? [])
  const after = stints?.find((s) => s.id === chosen.after) ?? firstAfter
  const before = stints?.find((s) => s.id === chosen.before) ?? firstBefore
  const [beforeId, afterId] = [before?.id, after?.id]

  useEffect(() => {
    if (beforeId === undefined || afterId === undefined) return
    let current = true
    api.compare(beforeId, afterId).then(
      (r) => {
        if (!current) return
        setResult(r)
        setProblem('')
      },
      (reason) => current && setProblem(String(reason)),
    )
    return () => {
      current = false
    }
    // `laps` : le stint en cours s'allonge à chaque tour.
  }, [beforeId, afterId, laps])

  if (!stints) return <p className="hint px-8 py-6" role="status">Lecture des stints…</p>
  if (!before || !after)
    return (
      <main className="px-8 py-6">
        <h1 className="h2">Il faut deux stints à comparer</h1>
        <p className="hint mt-1.5 max-w-2xl">
          {problem || 'Roule un stint, change un ou deux réglages dans l’écran Régler, puis roule un deuxième stint sur le même circuit.'}
        </p>
        <button className="btn mt-4" onClick={onDrive}>
          Aller rouler
        </button>
      </main>
    )

  const pickers = (
    <div className="flex flex-wrap gap-5">
      <StintSelect label="Avant" stints={stints} value={before.id} not={after.id} onChange={(id) => setChosen({ ...chosen, after: after.id, before: id })} />
      <StintSelect label="Après" stints={stints} value={after.id} not={before.id} onChange={(id) => setChosen({ before: before.id, after: id })} />
    </div>
  )
  const ready = result?.before.stint_id === before.id && result.after.stint_id === after.id
  return (
    <>
      {problem && <Problem>{problem}</Problem>}
      {!ready ? (
        <main className="flex flex-col gap-4 px-8 py-6">
          {pickers}
          {!problem && <p className="hint" role="status">Comparaison en cours…</p>}
        </main>
      ) : result.comparison ? (
        <Report
          {...{ result, pickers, onDrive, onTune }}
          proof={check(stints, before.id, after.id)}
          before={result.comparison.before} after={result.comparison.after} />
      ) : (
        <main className="flex flex-col gap-4 px-8 py-6">
          {pickers}
          <p>Un de ces stints n’a pas de tour complet à comparer.</p>
        </main>
      )}
    </>
  )
}

interface SelectProps {
  label: string
  stints: StintRow[]
  value: number
  not: number
  onChange: (id: number) => void
}

function StintSelect({ label, stints, value, not, onChange }: SelectProps) {
  return (
    <label className="inline-flex items-center gap-2 text-[15px]">
      <span className="text-muted">{label}</span>
      <select
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="min-h-11 border-b-2 border-ink bg-transparent px-1 font-semibold"
      >
        {stints
          .filter((s) => s.id !== not)
          .map((s) => (
            <option key={s.id} value={s.id}>
              {s.setup_name ?? 'Setup inconnu'}, {s.valid_laps} {s.valid_laps > 1 ? 'tours' : 'tour'}
              {s.started_at > 0 ? `, ${DATE.format(s.started_at * 1000)}` : ''}
            </option>
          ))}
      </select>
    </label>
  )
}

interface ReportProps {
  result: StintComparison
  before: Analysis
  after: Analysis
  /** Ce que dit le retour à l'ancien setup, s'il a été roulé. */
  proof: Check
  pickers: React.ReactNode
  onDrive: () => void
  onTune: () => void
}

function Report({ result, before, after, proof, pickers, onDrive, onTune }: ReportProps) {
  const [view, setView] = useState<'map' | 'curves'>('map')
  const [corner, setCorner] = useState<number | null>(null)
  const [problem, setProblem] = useState('')
  const [old, now] = [result.before.setup, result.after.setup]
  const changes = useMemo(
    () => (old && now ? differences(old.settings, valuesOf(now.settings)) : null),
    [old, now],
  )
  const gains = useMemo(() => cornerGains(before, after), [before, after])
  const gaps = weatherGaps(before, after)
  const fair = gaps.length === 0
  const measured = gain(before, after)
  const ms = measured.ms
  // Une piste plus froide ou plus gommée passerait pour un effet du setup.
  const clear = fair && measured.clear
  const [a, b] = [summary(before), summary(after)]
  const worries = doubts(before, after, changes?.length ?? null)
  const name = (side: 'before' | 'after') => result[side].file?.name ?? 'setup inconnu'
  const bestOf = (x: Analysis) => x.laps.reduce((p, q) => (q.time_ms < p.time_ms ? q : p))
  const gainOf = (number: number) => gains[after.corners.findIndex((c) => c.number === number)] ?? 0
  // Sur un ou deux tours, une faute de pilotage passerait pour un effet du setup.
  const short = Math.min(before.laps.length, after.laps.length) < MIN_LAPS
  const excuse = short ? TOO_SHORT : fair ? null : TOO_DIFFERENT
  const ranked = [...after.corners]
    .filter((c) => !excuse && Math.abs(gainOf(c.number)) >= VISIBLE_MS)
    .sort((x, y) => Math.abs(gainOf(y.number)) - Math.abs(gainOf(x.number)))
    .slice(0, 5)

  const choose = async (side: 'before' | 'after') => {
    const file = result[side].file
    if (!file) return
    try {
      await api.useSetup(file)
      // Sans comparaison juste, on ne retient pas que ces réglages ont échoué.
      const moves = fair ? (changes?.map((c) => c.move) ?? []) : []
      await api.setTried(moves, side === 'before')
      if (side === 'before') onDrive()
      else onTune()
    } catch (reason) {
      setProblem(String(reason))
    }
  }
  const different = !sameSetup(result.before.file, result.after.file)

  return (
    <>
      <Banner
        title={
          clear
            ? `Tu ${ms > 0 ? 'gagnes' : 'perds'} ${num(Math.abs(ms) / 1000, 2)} s par tour.${different ? (ms > 0 ? ' On garde ?' : ' On revient ?') : ''}`
            : fair
              ? 'Pas d’écart net entre les deux.'
              : 'Conditions trop différentes pour conclure.'
        }
        text={
          clear
            ? 'En moyenne sur les tours valides.'
            : fair
              ? 'La différence se noie dans tes variations d’un tour à l’autre.'
              : `D’un stint à l’autre : ${gaps.join(' ; ')}. Refais un stint quand la piste est semblable.`
        }
      >
        {different && result.before.file && (
          <button className={clear && ms < 0 ? 'btn' : 'btn-outline'} onClick={() => void choose('before')}>
            Revenir à {name('before')}
          </button>
        )}
        {different && result.after.file && (
          <button className={clear && ms < 0 ? 'btn-outline' : 'btn'} onClick={() => void choose('after')}>
            Garder {name('after')}
          </button>
        )}
      </Banner>
      {problem && <Problem>{problem}</Problem>}
      <main className="flex flex-wrap">
        <section className="flex min-w-0 flex-[999_1_620px] flex-col gap-5 px-8 py-6">
          {pickers}
          <table className="table">
            <thead>
              <tr>{['', 'Avant', 'Après', 'Écart'].map((h) => <th key={h}>{h}</th>)}</tr>
            </thead>
            <tbody>
              <Row label="Meilleur tour" from={lapTime(a.best)} to={lapTime(b.best)} gap={`${delta(b.best - a.best)} s`} good={fair && b.best < a.best} />
              <Row label="Moyenne" from={lapTime(a.mean)} to={lapTime(b.mean)} gap={`${delta(Math.round(b.mean - a.mean))} s`} good={fair && b.mean < a.mean} />
              <Row label="Écart entre les tours" from={`${seconds(a.spread)} s`} to={`${seconds(b.spread)} s`} gap={`${delta(b.spread - a.spread)} s`} good={fair && b.spread < a.spread} />
              <Row label="Vitesse maximale" from={amount('speed', a.top)} to={amount('speed', b.top)} gap={`${b.top - a.top >= 0.5 ? '+' : ''}${amount('speed', b.top - a.top)}`} good={fair && b.top > a.top + 0.5} />
            </tbody>
          </table>
          <div role="group" aria-label="Vue" className="flex self-start rounded ring-2 ring-ink ring-inset">
            {(['map', 'curves'] as const).map((id) => (
              <button
                key={id}
                aria-pressed={view === id}
                onClick={() => setView(id)}
                className="min-h-11 rounded px-4 text-[15px] font-bold aria-pressed:bg-ink aria-pressed:text-white"
              >
                {id === 'map' ? 'Circuit' : 'Courbes'}
              </button>
            ))}
          </div>
          {view === 'map' ? (
            <>
              <CircuitMap
                analysis={after}
                selected={corner ?? 0}
                onSelect={(n) => {
                  setCorner(n)
                  setView('curves')
                }}
                tint={(c) => {
                  const g = gainOf(c.number)
                  return excuse || Math.abs(g) < VISIBLE_MS ? null : g > 0 ? 'gain' : 'loss'
                }}
              />
              <p className="hint text-center">Bleu : plus rapide qu’avant. Rouge : plus lent. Clique un virage pour voir ses courbes.</p>
            </>
          ) : (
            <>
              <div role="group" aria-label="Virages" className="flex flex-wrap gap-2">
                {after.corners.map((c) => (
                  <button key={c.number} className="chip" aria-label={cornerName(c)} aria-pressed={c.number === corner} onClick={() => setCorner(c.number)}>
                    {c.number}
                  </button>
                ))}
                <button className="chip" aria-pressed={corner === null} onClick={() => setCorner(null)}>
                  Tour complet
                </button>
              </div>
              <Curves
                analysis={after}
                lap={bestOf(after)}
                reference={bestOf(before)}
                corner={after.corners.find((c) => c.number === corner) ?? null}
                names={[`Après, ${name('after')}`, `Avant, ${name('before')}`]}
              />
            </>
          )}
        </section>
        <aside className="flex min-w-0 flex-[1_1_380px] flex-col gap-6 bg-mist px-8 py-6">
          <section>
            <h2 className="h2 mb-2">Réglages testés</h2>
            {changes ? <Changes list={changes} empty="Les deux stints ont le même setup." /> : <p>Le setup d’un des stints est inconnu.</p>}
          </section>
          {changes && changes.length > 0 && (
            <Proof
              proof={proof}
              old={name('before')}
              onAgain={
                result.before.file &&
                (() => {
                  api.useSetup(result.before.file!).then(onDrive, (reason) => setProblem(String(reason)))
                })
              }
            />
          )}
          <section>
            <h2 className="h2 mb-2">Où ça change</h2>
            {ranked.length === 0 && <p>{excuse ?? 'Aucun virage ne sort du lot.'}</p>}
            <ul>
              {ranked.map((c) => (
                <li key={c.number} className="line">
                  <span>{cornerName(c)}</span>
                  <b className="tabular-nums">{delta(-Math.round(gainOf(c.number)))} s</b>
                </li>
              ))}
            </ul>
          </section>
          <Balance {...{ before, after, excuse }} />
          <Tyres before={before} after={after} ideal={now?.ideal_pressure ?? null} />
          <section>
            <h2 className="h2 mb-2">Fiabilité</h2>
            <div className="line">
              <span>Tours valides</span>
              <b>{before.laps.length} et {after.laps.length}</b>
            </div>
            <div className="line">
              <span>Piste</span>
              <b>{amount('temp', before.road_temp)}, puis {amount('temp', after.road_temp)}</b>
            </div>
            <div className="line">
              <span>Air</span>
              <b>{amount('temp', before.air_temp)}, puis {amount('temp', after.air_temp)}</b>
            </div>
            {gripKnown(before, after) && (
              <>
                <div className="line">
                  <span>Adhérence</span>
                  <b>{num(before.grip * 100, 1)} %, puis {num(after.grip * 100, 1)} %</b>
                </div>
                <div className="line">
                  <span>Vent</span>
                  <b>{amount('speed', before.wind)}, puis {amount('speed', after.wind)}</b>
                </div>
              </>
            )}
            <div className="line">
              <span>Essence au départ</span>
              <b>{num(before.fuel_start)} L, puis {num(after.fuel_start)} L</b>
            </div>
            {worries.length === 0 ? (
              <p className="mt-2 font-bold">Comparaison fiable.</p>
            ) : (
              worries.map((w) => <p key={w} className="mt-2">{w}</p>)
            )}
          </section>
        </aside>
      </main>
    </>
  )
}

interface ProofProps {
  proof: Check
  old: string
  onAgain: (() => void) | null
}

/** Essai A/B/A : l'ancien setup, le nouveau, puis l'ancien encore. */
function Proof({ proof, old, onAgain }: ProofProps) {
  return (
    <section>
      <div className="mb-2 flex items-center justify-between gap-3">
        <h2 className="h2">Essai A/B/A</h2>
        {proof.state !== 'missing' && (
          <span className={`tag ${proof.state === 'confirmed' ? 'bg-link text-white' : 'bg-accent'}`}>
            {proof.state === 'confirmed' ? 'Confirmé' : 'Pas confirmé'}
          </span>
        )}
      </div>
      {proof.state === 'missing' ? (
        <>
          <p>Reroule un stint avec « {old} », dans des conditions proches : si l’écart revient, il vient bien du setup, pas de toi ni de la piste.</p>
          {onAgain && (
            <button className="btn-outline mt-3" onClick={onAgain}>
              Reprendre {old} et rouler
            </button>
          )}
        </>
      ) : (
        <>
          <p>
            {proof.state === 'confirmed'
              ? `Avant et après l’essai, l’ancien setup donne le même verdict : le nouveau ${proof.gain > 0 ? 'fait gagner' : 'coûte'} ${num(Math.abs(proof.gain) / 1000, 2)} s par tour.`
              : 'En revenant à l’ancien setup, l’écart ne se retrouve pas. Il vient sans doute de la piste, des pneus ou de ton rythme.'}
          </p>
          <p className="hint mt-1">
            Retour à l’ancien setup : {lapTime(proof.stint.mean_ms)} de moyenne sur {proof.stint.valid_laps} tours.
          </p>
        </>
      )}
    </section>
  )
}

function Row(props: { label: string; from: string; to: string; gap: string; good: boolean }) {
  return (
    <tr>
      <td>{props.label}</td>
      <td>{props.from}</td>
      <td className="font-bold">{props.to}</td>
      <td className={`font-bold ${props.good ? 'text-link' : ''}`}>{props.gap}</td>
    </tr>
  )
}

/** Les défauts partis, restés ou apparus. */
function Balance({ before, after, excuse }: { before: Analysis; after: Analysis; excuse: string | null }) {
  const has = (x: Analysis, i: number) => {
    const d = x.corners[i]?.defect
    return d?.origin === 'setup' ? d : null
  }
  const lines = after.corners.flatMap((c, i) => {
    const [old, now] = [has(before, i), has(after, i)]
    if (!old && !now) return []
    const what = BEHAVIOUR[(now ?? old)!.behaviour]
    return { name: cornerName(c), text: `${what} ${!now ? 'disparu' : !old ? 'apparu' : 'encore là'}`, good: !now }
  })
  return (
    <section>
      <h2 className="h2 mb-2">Équilibre</h2>
      {excuse ? (
        <p>{excuse}</p>
      ) : !before.balance_known || !after.balance_known ? (
        <p>L’équilibre n’a pas pu être mesuré sur un des stints.</p>
      ) : lines.length === 0 ? (
        <p>Aucun défaut, ni avant ni après.</p>
      ) : (
        <ul>
          {lines.map(({ name, text, good }) => (
            <li key={name} className="line">
              <span>{name}</span>
              <span className={`tag ${good ? 'bg-link text-white' : 'bg-accent'}`}>{text}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

interface TyresProps {
  before: Analysis
  after: Analysis
  ideal: IdealPressure | null
}

function Tyres({ before, after, ideal }: TyresProps) {
  return (
    <section>
      <h2 className="h2 mb-2">Pression à chaud</h2>
      {WHEELS.map((name, i) => (
        <div key={name} className="line">
          <span>{name}</span>
          <span className="tabular-nums">
            {inUnit('pressure', before.tyres[i]!.pressure)}, puis <b>{amount('pressure', after.tyres[i]!.pressure)}</b>
          </span>
        </div>
      ))}
      {ideal && (
        <p className="hint mt-1">
          Cible : {amount('pressure', ideal.front)} à l’avant, {inUnit('pressure', ideal.rear)} à l’arrière.
        </p>
      )}
    </section>
  )
}
