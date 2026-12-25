<script lang="ts">
  // What can be done with one article. The sheet around it bears the name of its dictionary.
  import { backend } from './backend';
  import { readable, type Article } from './article';
  import { t } from './i18n';
  import Icon from './Icon.svelte';
  import { sitesOf } from './pictures';

  let { article, voice, several, oncopy, onshare, onplay, onpictures, ononly, onmute, onabout }: {
    article: Article;
    /** It has a recording. */
    voice: boolean;
    /** There are other dictionaries on the page. */
    several: boolean;
    oncopy: () => void;
    onshare: () => void;
    onplay: () => void;
    /** Load these pictures from sites. */
    onpictures: (urls: string[]) => void;
    ononly: () => void;
    onmute: () => void;
    onabout: () => void;
  } = $props();

  let pictures = $state<string[]>([]);
  $effect(() => {
    void backend.call('pictures', { id: article.id, word: article.words.join('\n') }).then((p) => (pictures = p), () => {});
  });
</script>

{#if readable(article)}
  <button onclick={oncopy}><Icon name="copy" />{t('articleCopy', article.words.join(', '))}</button>
  <button onclick={onshare}><Icon name="share" />{t('articleShare', article.words.join(', '))}</button>
{/if}
{#if voice}<button onclick={onplay}><Icon name="speak" />{t('articlePlay')}</button>{/if}
{#if pictures.length}<button onclick={() => onpictures(pictures)}><Icon name="picture" /><span>{t('articlePictures', String(pictures.length))}<small dir="ltr">{sitesOf(pictures).slice(0, 3).join(', ')}{sitesOf(pictures).length > 3 ? '…' : ''}</small></span></button>{/if}
{#if several}
  <button onclick={ononly}><Icon name="only" />{t('articleOnly')}</button>
  <button onclick={onmute}><Icon name="hide" />{t('articleMute')}</button>
{/if}
<button onclick={onabout}><Icon name="books" />{t('articleAbout')}</button>

<style>
  button {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 48px;
    padding: 8px 24px;
    text-align: left;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--dim);
    font-size: 13px;
  }
  button:active {
    background: var(--soft);
  }
  button > :global(svg) {
    margin-right: 18px;
  }
</style>
