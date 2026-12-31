import { useEffect, useRef, useState } from 'react'
import { api, type Binding, type Question, type Topic, type WheelButton } from '../api'
import { Line } from './Line'

const NAMES: Record<Question, string> = {
  summary: 'Résumé',
  last_lap: 'Mon dernier tour ?',
  best_lap: 'Mon meilleur tour ?',
  losing: 'Où je perds ?',
  tyres: 'Les pneus ?',
  fuel: 'L’essence ?',
  finish: 'Je peux finir ?',
  left: 'Combien de tours ?',
  place: 'Ma position ?',
  gaps: 'Les écarts ?',
  stop: 'Quand est l’arrêt ?',
  window: 'Undercut ou overcut ?',
  brakes: 'Les freins ?',
  track: 'La piste ?',
  trial: 'Où en est mon stint ?',
  repeat: 'Répète',
  hush: 'Tais-toi, puis reparle',
  mark: 'Marque ce moment',
}
const HAT = ['Croix haut', 'Croix droite', 'Croix bas', 'Croix gauche']
/** Le pilote a ce temps pour appuyer, en ms. */
const PATIENCE = 15_000

export const label = (b: WheelButton) =>
  b.device === 'keyboard' ? `Touche F${b.number}` : (HAT[b.number - 1000] ?? `Bouton ${b.number}`)

/** Le réglage après avoir donné ce bouton à cette question : un seul bouton
 *  par question, une seule question par bouton. */
export function bind(buttons: Binding[], question: Question, button: WheelButton): Binding[] {
  const same = (b: WheelButton) => b.device === button.device && b.number === button.number
  return [...buttons.filter((b) => b.question !== question && !same(b.button)), { question, button }]
}

export function WheelButtons({ buttons, onChange }: { buttons: Binding[]; onChange: (buttons: Binding[]) => void }) {
  const [topics, setTopics] = useState<Topic[]>([])
  const [waiting, setWaiting] = useState<Question | null>(null)
  const [missed, setMissed] = useState(false)
  useEffect(() => void api.questions().then(setTopics), [])

  const caught = useRef<(button: WheelButton) => void>(() => {})
  useEffect(() => {
    caught.current = (button) => {
      if (waiting) onChange(bind(buttons, waiting, button))
      setWaiting(null)
    }
  })
  useEffect(() => {
    if (!waiting) return
    let on = true
    const until = Date.now() + PATIENCE
    const timer = setInterval(() => {
      if (Date.now() > until) {
        setWaiting(null)
        setMissed(true)
        return
      }
      void api.catchButton().then((button) => {
        if (on && button) caught.current(button)
      })
    }, 100)
    return () => {
      on = false
      clearInterval(timer)
    }
  }, [waiting])

  const wait = (question: Question | null) => {
    setMissed(false)
    setWaiting(question)
  }
  return (
    <>
      <h3 className="h2 mt-6">Questions au volant</h3>
      <Line
        title="Demande, il répond"
        text="Donne un bouton de ton volant à chaque question qui t’intéresse. Il répond tout de suite, même en virage, et même si tu as coupé l’assistant. Les touches F13 à F24 marchent aussi : envoie-les depuis Macro Deck ou un autre boîtier."
      />
      {missed && (
        <p role="alert" className="alert my-2.5">
          Aucun bouton reçu. Vérifie que ton volant est branché et allumé, puis recommence. Au clavier, seules les
          touches F13 à F24 comptent.
        </p>
      )}
      <ul>
        {topics.map(({ question, id, example }) => {
          const bound = buttons.find((b) => b.question === question)
          const name = NAMES[question]
          return (
            <li key={question} className="line">
              <button className="chip" aria-label={`Écouter : ${name}`} onClick={() => void api.tryLine(id)}>
                Écouter
              </button>
              <div className="min-w-0 flex-1">
                <b>{name}</b>
                <div className="hint select-text">« {example.charAt(0).toUpperCase() + example.slice(1)} »</div>
              </div>
              {waiting === question ? (
                <>
                  <span role="status" className="tag">Appuie sur le bouton…</span>
                  <button className="btn-outline" onClick={() => wait(null)}>
                    Annuler
                  </button>
                </>
              ) : (
                <>
                  {bound && (
                    <button
                      className="btn-outline"
                      aria-label={`${name} : enlever le bouton`}
                      onClick={() => onChange(buttons.filter((b) => b !== bound))}
                    >
                      Enlever
                    </button>
                  )}
                  <button
                    className={bound ? 'btn' : 'btn-outline'}
                    aria-label={`${name} : ${bound ? `${label(bound.button)}, changer` : 'choisir un bouton'}`}
                    onClick={() => wait(question)}
                  >
                    {bound ? label(bound.button) : 'Choisir'}
                  </button>
                </>
              )}
            </li>
          )
        })}
      </ul>
    </>
  )
}
