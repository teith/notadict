import './old';
import { mount } from 'svelte';
import { backend } from './lib/backend';
import { ready } from './lib/i18n';
import { colored } from './lib/settings.svelte.ts';
import './app.css';
import './lib/touch';

// The app is not even read before its texts are there: some are needed at once.
void Promise.all([ready, colored]).then(() => import('./App.svelte')).then(({ default: App }) => {
  mount(App, { target: document.getElementById('app')! });
  backend.shown?.();
});
