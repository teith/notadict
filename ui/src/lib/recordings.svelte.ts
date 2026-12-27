// Which dictionaries have recordings. The core looks through the names of all files for that, so
// it is asked only when somebody opens the list of dictionaries, and by one question at a time.
import { backend } from './backend';

/** What was known the last time stays on the screen until there is a newer answer. */
let ids = $state.raw(new Set<string>());
let asking = false;
let again = false;

export const hasSound = (id: string) => ids.has(id);

export async function learnSounds() {
  if (asking) return void (again = true);
  asking = true;
  do {
    again = false;
    const found = await backend.call('with_sounds', {}).catch(() => undefined);
    if (found) ids = new Set(found);
  } while (again);
  asking = false;
}
