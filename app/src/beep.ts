import { useEffect, useRef } from 'react'
import { api, type Stint } from './api'

const NOTE_HZ = 880
const LENGTH_S = 0.18

/** Deux notes courtes, assez aiguës pour passer par-dessus le moteur. */
export async function beep() {
  const audio = new AudioContext()
  const volume = audio.createGain()
  volume.gain.value = 0.25
  volume.connect(audio.destination)
  for (const i of [0, 1]) {
    const note = audio.createOscillator()
    note.frequency.value = NOTE_HZ * (1 + i / 2)
    note.connect(volume)
    note.start(audio.currentTime + i * LENGTH_S * 1.5)
    note.stop(audio.currentTime + i * LENGTH_S * 1.5 + LENGTH_S)
    if (i === 1) note.onended = () => void audio.close()
  }
}

/** Prévient, si le pilote l'a demandé, que le stint vient de se terminer. */
export function useDoneBeep(state: Stint['state'] | undefined) {
  const before = useRef(state)
  useEffect(() => {
    if (before.current === 'running' && state === 'done')
      void api.settings().then((s) => (s.sound ? beep() : undefined))
    before.current = state
  }, [state])
}
