// The same question to several boards, for a dialog that needs all of the answers.
import { useEffect, useState } from 'preact/hooks'
import { askBoard, atMost, unanswered, type Passed } from './others.ts'
import type { BoardName } from './types.ts'

/** Asked once, of the boards there were when the dialog opened; `not` says of the others why there is no answer. */
export function useAnswers<T>(boards: BoardName[], own: string, what: Passed): { asked: BoardName[]; had: { id: string; got: T }[]; not: { board: BoardName; text: string }[]; waiting: boolean } {
  const [had, setHad] = useState<{ id: string; got: T }[]>([])
  const [not, setNot] = useState<{ board: BoardName; text: string }[]>([])
  const [asked] = useState(boards)
  useEffect(() => {
    const four = atMost(4)
    for (const b of asked) {
      void four(() => askBoard<T>(b.id, own, what, {}))
        .then((got) => setHad((old) => [...old, { id: b.id, got }]), (e: unknown) => setNot((old) => [...old, { board: b, text: `${b.name}: ${unanswered(e)}` }]))
    }
  }, [])
  return { asked, had, not, waiting: had.length + not.length < asked.length }
}
