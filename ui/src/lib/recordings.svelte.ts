// Which dictionaries have recordings. The core looks through the names of all files for that, so
// it is asked only when somebody opens the list of dictionaries, and by one question at a time.
import { backend } from './backend';

/** What was known the last time stays on the screen until there is a newer answer. */
let ids = $state.raw(new Set<string>());
let asking = false;
let again = false;

/** How many times the folders were looked through. Recordings come and go without a change in the list of dictionaries. */
let looks = $state(0);
export const lookedThrough = () => void looks++;

export const hasSound = (id: string) => ids.has(id);

/** In an effect it is asked again after each look through the folders. */
export function learnSounds() {
  void looks;
  void ask();
}

/** For groups with that condition. Undefined when nobody can tell now. */
export async function soundsNow() {
  const found = await backend.call('with_sounds', {}).catch(() => undefined);
  if (found) ids = new Set(found);
  return found && ids;
}

async function ask() {
  if (asking) return void (again = true);
  asking = true;
  do {
    again = false;
    const found = await backend.call('with_sounds', {}).catch(() => undefined);
    if (found) ids = new Set(found);
  } while (again);
  asking = false;
}
