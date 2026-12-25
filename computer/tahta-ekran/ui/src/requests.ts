// Everything that can be asked, from the list the board's program is tested
// against too: a request that is not on it does not build.
import type list from '../../../../contracts/yonetim-istekler.json'

export type RequestName = keyof typeof list
/** The words of one part: `Of<'printers'>` is `'add' | 'cancel' | …`. */
export type Of<Part extends string> = RequestName extends infer R ? R extends `${Part}.${infer What}` ? What : never : never
/** What the board may say it can: a request, a kind of step, or a part of a page. */
export type Ability = RequestName | `step.${string}` | 'web.home'
