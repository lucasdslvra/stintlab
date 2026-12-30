import { useEffect, useRef, useState } from 'react'
import type { Setup, Snapshot } from '../api'
import { useDriven } from '../car3d/driven'
import type { TyreView } from '../car3d/tyres'
import { chooseGum, chosenGum, gumOf, GUMS, type Gum } from '../gum'
import { WHEELS } from '../pressures'
import { amount, inUnit, unit } from '../units'

const TYPES = (Object.keys(GUMS) as Gum[]).filter((g) => g !== 'other')

/** Les quatre pneus de la voiture, ou des pneus génériques si son modèle est illisible. */
export function Tyres({ snapshot, setup }: { snapshot: Snapshot; setup: Setup | null }) {
  const { live } = snapshot
  const tyres = live?.tyres ?? null
  const name = live?.compound ?? ''
  const [, refresh] = useState(0)
  const known = gumOf(name)
  const gum = known === 'other' ? (chosenGum(name) ?? 'other') : known
  const driven = useDriven(snapshot)
  const canvases = useRef<(HTMLCanvasElement | null)[]>([])
  const temps = tyres?.map((t): [number, number, number] => [Math.round(t.inner), Math.round(t.middle), Math.round(t.outer)]) ?? null
  const own = useWheels(canvases, { gum, text: gum === 'other' ? name : GUMS[gum].name, temps, car: driven?.car ?? null })
  const ideal = idealFor(setup, name)
  return (
    <section>
      <h2 className="h2">Pneus en direct</h2>
      <div className="flex min-h-10 flex-wrap items-center gap-x-2.5 gap-y-1 pt-2">
        {name ? (
          <>
            <i className="size-3 rounded-full" style={{ background: GUMS[gum].color }} />
            <b>{GUMS[gum].name}</b>
            <span className="hint">{name}</span>
          </>
        ) : (
          <span className="hint">Le type de pneu s’affiche quand tu es en piste.</span>
        )}
        {name && known === 'other' && (
          <label className="flex items-center gap-2 text-sm">
            Quel type ?
            <select
              className="select"
              value={chosenGum(name) ?? ''}
              title="Le nom donné par la voiture ne dit pas son type. Ton choix est retenu pour ce nom."
              onChange={(e) => {
                chooseGum(name, (e.target.value || null) as Gum | null)
                refresh((n) => n + 1)
              }}
            >
              <option value="">Je ne sais pas</option>
              {TYPES.map((g) => (
                <option key={g} value={g}>
                  {GUMS[g].name}
                </option>
              ))}
            </select>
          </label>
        )}
        <span className="hint ml-auto text-sm">{own ? `Roues de la ${snapshot.session?.car_name ?? 'voiture'}` : ''}</span>
      </div>
      <div className="grid grid-cols-4 gap-3 py-2">
        {WHEELS.map((wheel, i) => {
          const tyre = tyres?.[i]
          const [inner, middle, outer] = temps?.[i] ?? [null, null, null]
          // Dans l'ordre du dessin : l'extérieur est à gauche pour les roues gauches.
          const row = i % 2 === 0 ? [outer, middle, inner] : [inner, middle, outer]
          return (
            <div key={wheel} className="min-w-0 text-center tabular-nums">
              <canvas
                ref={(e) => {
                  canvases.current[i] = e
                }}
                className="block h-36 w-full"
                aria-hidden
              />
              <div className="text-sm text-muted">{wheel}</div>
              <div>
                <span className="text-lg leading-snug font-medium">{tyre ? inUnit('pressure', tyre.pressure) : '–'}</span>{' '}
                {unit('pressure')}
              </div>
              <div className="text-sm text-soft">
                {row.map((t) => (t === null ? '–' : inUnit('temp', t))).join(' / ')} {unit('temp')}
              </div>
              <div className="text-sm text-muted">cœur {tyre ? inUnit('temp', tyre.core) : '–'}</div>
            </div>
          )
        })}
      </div>
      <p className="hint text-center text-sm">
        {ideal && `Cible à chaud : ${amount('pressure', ideal.front)} à l’avant, ${inUnit('pressure', ideal.rear)} à l’arrière. `}
        Températures dans l’ordre du dessin.
      </p>
    </section>
  )
}

/** La pression idéale du setup, seulement s'il est fait pour la gomme montée. */
function idealFor(setup: Setup | null, name: string) {
  if (!setup || !name) return null
  const choice = setup.settings.find((s) => s.kind === 'compound')
  const only = setup.locked.find((s) => s.kind === 'compound')?.label
  return (choice ? choice.choices[choice.value] : only) === name ? setup.ideal_pressure : null
}

interface Drawing {
  gum: Gum
  text: string
  temps: [number, number, number][] | null
  car: Parameters<ReturnType<typeof import('../car3d/tyres').createTyres>['draw']>[1]
}

/** Dessine les pneus quand ils changent. Vrai si ce sont ceux de la voiture. */
function useWheels(canvases: { current: (HTMLCanvasElement | null)[] }, drawing: Drawing): boolean {
  const [own, setOwn] = useState(false)
  const last = useRef(drawing)
  const redraw = useRef(() => {})
  useEffect(() => {
    let open = true
    let stop = () => {}
    const start = async () => {
      const [{ createTyres }] = await Promise.all([
        import('../car3d/tyres'),
        // Le nom est peint sur le flanc : il faut la police avant.
        document.fonts.load('600 58px "IBM Plex Sans Variable"').catch(() => null),
      ])
      if (!open) return
      const painter = createTyres()
      const draw = () => {
        if (!open) return
        const { gum, text, temps, car } = last.current
        const views = canvases.current.flatMap((canvas, wheel): TyreView[] =>
          canvas ? [{ canvas, wheel, gum, text, temps: temps?.[wheel] ?? null }] : [],
        )
        setOwn(painter.draw(views, car, draw))
      }
      redraw.current = draw
      addEventListener('resize', draw)
      stop = () => {
        removeEventListener('resize', draw)
        painter.dispose()
      }
      draw()
    }
    // Sans carte graphique utilisable, les chiffres suffisent.
    start().catch(() => canvases.current.forEach((c) => c && (c.hidden = true)))
    return () => {
      open = false
      redraw.current = () => {}
      stop()
    }
  }, [canvases])
  const { gum, text, temps, car } = drawing
  const heat = temps?.join() ?? ''
  useEffect(() => {
    last.current = drawing
    redraw.current()
    // `drawing` est refait à chaque image : seul son contenu compte.
  }, [gum, text, heat, car])
  return own
}
