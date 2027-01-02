// Everything on the screen of settings. To add a setting, add a line to `options`:
// it takes its place in the category and is found by its name, explanation, choices
// and the words in `find`, all in the language of the interface.
import type { Component } from 'svelte';
import { backend, native } from '../backend';
import { t, type Key } from '../i18n';
import { languages } from '../languages';
import { panelOn, prefs, setList, setPanel, type Prefs } from '../settings.svelte.ts';
import SiteList from '../SiteList.svelte';
import BriefFrom from './BriefFrom.svelte';
import BarsLink from './BarsLink.svelte';
import About from './About.svelte';
import Backup from './Backup.svelte';
import Colors from './Colors.svelte';
import Css from './Css.svelte';
import DictsLink from './DictsLink.svelte';
import Js from './Js.svelte';
import HelpLink from './HelpLink.svelte';
import History from './History.svelte';
import PanelButton from './PanelButton.svelte';
import PanelWidth from './PanelWidth.svelte';
import { parts, type PartId } from './parts.svelte.ts';
import RelatedGroups from './RelatedGroups.svelte';
import Reset from './Reset.svelte';
import Scale from './Scale.svelte';
import TickPower from './TickPower.svelte';
import TextsLink from './TextsLink.svelte';
import Updates from './Updates.svelte';

/** What settings can ask the app for. */
export interface Host {
  /** Words in the history. */
  history: number;
  onsave: () => void;
  onclear: () => void;
  onsay: (text: string) => void;
  ondicts: () => void;
  ontexts: () => void;
  onbars: () => void;
  onhelp: () => void;
}
type Of<T> = { [K in keyof Prefs]: Prefs[K] extends T ? K : never }[keyof Prefs];
type Choice = string | number;

interface Common {
  part: PartId;
  name: Key;
  about?: Key | (() => Key);
  /** Other words people may look for it by, separated by spaces. */
  find?: Key;
  /** Not everywhere there is something to set. */
  when?: () => boolean;
  /** The name above its card. Options in a row with the same one share the card, those without any too. */
  head?: Key;
}
export type Option = Common &
  (
    | { kind: 'toggle'; key: Of<boolean>; /** What is in force, when more than this one key decides. */ now?: () => boolean; set?: (on: boolean) => void }
    | { kind: 'choose'; key: Of<Choice>; choices: () => (readonly [Choice, string])[]; /** What is in force, when it is not what was chosen. */ now?: () => Choice }
    /** Draws itself: one row of a card, or with `block` a card of its own under its name. */
    | { kind: 'view'; /* Takes `host: Host` if it needs the app. */ view: Component<any>; block?: boolean }
  );

const android = () => native && /Android/.test(navigator.userAgent);
const numbers = (...all: number[]) => all.map((n) => [n, String(n)] as const);
/** Holding a word shows its translation. */
const briefly = () => prefs.holdBrief && !prefs.holdTab;
const few = () => [[0, t('all')] as const, ...numbers(1, 2, 3, 5, 7, 10, 15, 20)];

export const options: Option[] = [
  { part: 'look', name: 'setPalette', find: 'findPalette', kind: 'view', view: Colors, block: true },
  { part: 'look', head: 'headApp', name: 'setLanguage', about: 'setLanguageAbout', find: 'findLanguage', kind: 'choose', key: 'lang', choices: () => [['', t('languageSystem')], ...languages.map((l) => [l.code, l.name] as const)] },
  { part: 'look', head: 'headRead', name: 'setReader', about: 'setReaderAbout', find: 'findReader', kind: 'toggle', key: 'reader' },
  { part: 'look', head: 'headRead', name: 'setArrows', about: 'setArrowsAbout', find: 'findArrows', kind: 'choose', key: 'arrows', choices: () => [['', t('off')], ['pages', t('arrowsPages')], ['dicts', t('arrowsDicts')]] },

  { part: 'article', head: 'headText', name: 'fontSize', about: 'fontSizeAbout', find: 'findScale', kind: 'view', view: Scale },
  { part: 'article', head: 'headText', name: 'setCondensed', about: 'setCondensedAbout', kind: 'toggle', key: 'condensed' },
  { part: 'article', head: 'headText', name: 'setExtra', about: 'setExtraAbout', kind: 'toggle', key: 'extra' },
  { part: 'article', head: 'headPage', name: 'setStop', about: 'setStopAbout', kind: 'choose', key: 'stopAfter', choices: few },
  { part: 'article', head: 'headPage', name: 'setCollapse', about: 'setCollapseAbout', find: 'findCollapse', kind: 'choose', key: 'collapseAfter', choices: few },
  { part: 'article', head: 'headPage', name: 'setLink', about: 'setLinkAbout', kind: 'choose', key: 'linkDict', choices: () => [['first', t('linkFirst')], ['only', t('linkOnly')], ['', t('linkUsual')]] },
  { part: 'article', head: 'headColors', name: 'setColors', about: 'setColorsAbout', find: 'findTheme', kind: 'choose', key: 'colors', choices: () => [[0, t('colorsOwn')], [1, t('colorsDark')], [2, t('colorsAll')]] },
  { part: 'article', head: 'headColors', name: 'setPictures', about: 'setPicturesAbout', find: 'findPictures', when: () => prefs.colors > 0, kind: 'toggle', key: 'pictures' },
  { part: 'article', head: 'headColors', name: 'setColored', about: 'setColoredAbout', kind: 'toggle', key: 'colored' },
  { part: 'article', head: 'headColors', name: 'setStress', about: 'setStressAbout', kind: 'toggle', key: 'stress' },
  { part: 'article', head: 'headMedia', name: 'setAutoplay', about: 'setAutoplayAbout', find: 'findAutoplay', kind: 'toggle', key: 'autoplay' },
  { part: 'article', head: 'headMedia', name: 'setWikiPictures', about: 'setWikiPicturesAbout', find: 'findWikiPictures', kind: 'toggle', key: 'wikiPictures' },
  { part: 'article', name: 'customCss', about: 'customCssAbout', find: 'findCss', kind: 'view', view: Css, block: true },
  { part: 'article', name: 'customJs', about: 'customJsAbout', find: 'findJs', kind: 'view', view: Js, block: true },

  { part: 'panel', name: 'setPanel', about: 'setPanelAbout', find: 'findSwipe', kind: 'toggle', key: 'panel', now: panelOn, set: setPanel },
  { part: 'panel', name: 'panelWidth', about: 'panelWidthAbout', when: panelOn, kind: 'view', view: PanelWidth },
  { part: 'panel', head: 'panelOpen', name: 'setSwipe', about: () => ({ page: 'setSwipeAbout', edge: 'setSwipeEdge', bar: 'setSwipeBar', '': 'setSwipeOff' } as const)[prefs.swipe], find: 'findSwipe', when: () => panelOn() && !prefs.reader, kind: 'choose', key: 'swipe', choices: () => [['page', t('swipePage')], ['edge', t('swipeEdge')], ['bar', t('swipeBar')], ['', t('off')]] },
  { part: 'panel', head: 'panelOpen', name: 'setSwipeFar', about: 'setSwipeFarAbout', find: 'findSwipe', when: () => panelOn() && !!prefs.swipe && !prefs.reader, kind: 'choose', key: 'swipeFar', choices: () => [[0, t('swipeShort')], [1, t('swipeUsual')], [2, t('swipeLong')]] },
  { part: 'panel', head: 'panelOpen', name: 'panelButton', about: 'panelButtonAbout', find: 'findBars', when: panelOn, kind: 'view', view: PanelButton },
  { part: 'panel', head: 'panelLists', name: 'kindWords', about: 'panelWordsAbout', when: panelOn, kind: 'toggle', key: 'panelWords', set: (on) => setList('panelWords', on) },
  { part: 'panel', head: 'panelLists', name: 'related', about: 'panelTiedAbout', find: 'findRelated', when: panelOn, kind: 'toggle', key: 'panelTied', set: (on) => setList('panelTied', on) },
  { part: 'panel', head: 'panelLists', name: 'panelFirst', about: 'panelFirstAbout', when: () => panelOn() && prefs.panelWords && prefs.panelTied, kind: 'choose', key: 'panelFirst', choices: () => [['words', t('kindWords')], ['related', t('related')], ['', t('panelLast')]] },
  { part: 'panel', head: 'panelAll', name: 'panelAllWords', about: 'panelAllWordsAbout', find: 'findPanelAll', when: () => panelOn() && prefs.panelWords, kind: 'toggle', key: 'panelAllWords' },
  { part: 'panel', head: 'panelAll', name: 'panelAllTied', about: 'panelAllTiedAbout', find: 'findPanelAll', when: () => panelOn() && prefs.panelTied, kind: 'toggle', key: 'panelAllTied' },
  { part: 'panel', head: 'panelAll', name: 'panelAsk', about: 'panelAskAbout', find: 'findPanelAll', when: () => panelOn() && ((prefs.panelWords && prefs.panelAllWords) || (prefs.panelTied && prefs.panelAllTied)), kind: 'toggle', key: 'panelAsk' },
  { part: 'panel', name: 'setRelated', about: 'setRelatedAbout', find: 'findRelated', when: () => panelOn() && prefs.panelTied, kind: 'view', view: RelatedGroups, block: true },

  { part: 'touch', head: 'headWord', name: 'setTap', about: 'setTapAbout', find: 'findTap', kind: 'toggle', key: 'tapWord' },
  { part: 'touch', head: 'headWord', name: 'setHoldTab', about: () => (prefs.holdTab ? 'setHoldTabOn' : prefs.holdBrief ? 'setHoldTabBrief' : 'setHoldTabOff'), find: 'findHold', kind: 'toggle', key: 'holdTab' },
  { part: 'touch', head: 'headWord', name: 'setHoldBrief', about: 'setHoldBriefAbout', find: 'findHold', when: () => !prefs.holdTab, kind: 'toggle', key: 'holdBrief' },
  { part: 'touch', head: 'headWord', name: 'setSwipeTab', about: 'setSwipeTabAbout', find: 'findSwipe', kind: 'toggle', key: 'swipeTab' },
  { part: 'touch', head: 'headWord', name: 'setSwipePhrase', about: 'setSwipePhraseAbout', find: 'findSwipe', when: () => prefs.swipeTab && !prefs.holdTab, kind: 'toggle', key: 'swipePhrase' },
  { part: 'touch', head: 'headBrief', name: 'briefFrom', find: 'findHold', when: briefly, kind: 'view', view: BriefFrom },
  { part: 'touch', head: 'headBrief', name: 'briefMost', about: 'briefMostAbout', find: 'findHold', when: briefly, kind: 'choose', key: 'briefMost', choices: () => numbers(1, 2, 4) },
  { part: 'touch', head: 'headBrief', name: 'briefSize', about: 'briefSizeAbout', find: 'findHold', when: briefly, kind: 'choose', key: 'briefSize', choices: () => [[13, t('sizeSmall')], [15, t('sizeUsual')], [18, t('sizeLarge')], [22, t('sizeHuge')]] },
  { part: 'touch', head: 'headBrief', name: 'briefWord', about: 'briefWordAbout', find: 'findHold', when: briefly, kind: 'toggle', key: 'briefWord' },
  { part: 'touch', head: 'headBrief', name: 'briefSound', about: 'briefSoundAbout', find: 'findHold', when: briefly, kind: 'toggle', key: 'briefSound' },
  { part: 'touch', head: 'headBrief', name: 'briefDict', about: 'briefDictAbout', find: 'findHold', when: briefly, kind: 'toggle', key: 'briefDict' },
  { part: 'touch', head: 'headGestures', name: 'setDouble', about: 'setDoubleAbout', find: 'findDouble', kind: 'toggle', key: 'doubleTap' },
  { part: 'touch', head: 'headGestures', name: 'setPinch', about: 'setPinchAbout', find: 'findScale', kind: 'choose', key: 'pinch', choices: () => [['one', t('pinchOne')], ['all', t('pinchAll')], ['', t('off')]] },
  { part: 'touch', head: 'headKeys', name: 'setVolume', about: 'setVolumeAbout', when: android, kind: 'toggle', key: 'volumeKeys' },
  { part: 'touch', name: 'help', find: 'findHelp', kind: 'view', view: HelpLink },

  { part: 'bars', head: 'headBars', name: 'bars', about: 'barsAbout', find: 'findBars', kind: 'view', view: BarsLink },
  { part: 'bars', head: 'headBars', name: 'setSearchLow', about: 'setSearchLowAbout', kind: 'toggle', key: 'searchLow' },
  { part: 'bars', head: 'headBars', name: 'setHideBars', about: 'setHideBarsAbout', find: 'findHideBars', kind: 'toggle', key: 'hideBars' },
  { part: 'bars', head: 'tabs', name: 'setTabs', about: 'setTabsAbout', kind: 'choose', key: 'tabs', choices: () => [['strip', t('tabsStrip')], ['low', t('tabsLow')], ['cards', t('tabsCards')]] },
  { part: 'bars', head: 'tabs', name: 'setTabsList', about: 'setTabsListAbout', kind: 'choose', key: 'tabsAll', choices: () => [['cards', t('tabsAsCards')], ['list', t('tabsAsList')]] },
  { part: 'bars', head: 'tabs', name: 'setSwipeTabs', about: 'setSwipeTabsAbout', find: 'findSwipe', kind: 'toggle', key: 'swipeTabs' },
  { part: 'bars', head: 'tabs', name: 'setTick', about: 'setTickAbout', when: () => android() && prefs.swipeTabs, kind: 'view', view: TickPower },
  { part: 'bars', head: 'tabs', name: 'setEachTab', about: 'setEachTabAbout', kind: 'toggle', key: 'eachTab' },
  { part: 'bars', head: 'tabs', name: 'setBehind', about: 'setBehindAbout', kind: 'toggle', key: 'tabsBehind' },
  { part: 'bars', head: 'headStrip', name: 'setDictIcons', about: 'setDictIconsAbout', kind: 'choose', key: 'dictIcons', choices: () => [['', t('off')], ['top', t('tabsStrip')], ['low', t('tabsLow')]] },
  { part: 'bars', head: 'headStrip', name: 'setDictNames', about: 'setDictNamesAbout', when: () => !!prefs.dictIcons, kind: 'toggle', key: 'dictNames' },

  { part: 'search', head: 'headWhere', name: 'groupsManage', about: 'groupsManageAbout', find: 'findDicts', kind: 'view', view: DictsLink },
  { part: 'search', head: 'headWhere', name: 'texts', about: 'textsHow', find: 'findTexts', kind: 'view', view: TextsLink },
  { part: 'search', head: 'headResults', name: 'setDeep', about: 'setDeepAbout', kind: 'choose', key: 'deep', choices: () => [[0, t('no')], ...numbers(1, 2, 3, 4, 5, 6, 7, 8, 9)] },
  { part: 'search', head: 'headResults', name: 'setMatches', about: 'setMatchesAbout', find: 'findMatches', kind: 'choose', key: 'matches', choices: () => numbers(20, 50, 100, 200, 500) },
  { part: 'search', head: 'headField', name: 'setKeyboard', about: 'setKeyboardAbout', find: 'findKeyboard', when: android, kind: 'toggle', key: 'keyboard' },
  { part: 'search', head: 'headField', name: 'setSelectWord', about: 'setSelectWordAbout', kind: 'toggle', key: 'selectWord' },
  { part: 'search', name: 'setPopupFull', about: 'setPopupFullAbout', find: 'findPopup', when: android, kind: 'toggle', key: 'popupFull' },
  { part: 'search', name: 'sites', about: 'siteAbout', find: 'findSites', kind: 'view', view: SiteList, block: true },

  { part: 'data', head: 'history', name: 'setHistory', about: 'setHistoryAbout', kind: 'choose', key: 'historySize', choices: () => [[0, t('off')], ...numbers(50, 100, 250, 500, 1000)] },
  { part: 'data', head: 'history', name: 'history', find: 'findHistory', kind: 'view', view: History },
  { part: 'data', head: 'headStats', name: 'setStats', about: 'setStatsAbout', kind: 'toggle', key: 'stats' },
  { part: 'data', name: 'backup', about: 'backupAbout', find: 'findBackup', kind: 'view', view: Backup, block: true },
  { part: 'data', name: 'resetAll', about: 'resetAllAbout', find: 'findReset', kind: 'view', view: Reset },
  { part: 'data', head: 'updates', name: 'setUpdates', about: 'setUpdatesAbout', find: 'findUpdates', when: () => !!backend.update, kind: 'toggle', key: 'updates' },
  { part: 'data', head: 'updates', name: 'updateCheck', find: 'findUpdates', when: () => !!backend.update, kind: 'view', view: Updates },
  { part: 'data', name: 'aboutApp', find: 'findAbout', kind: 'view', view: About, block: true },
];
export const aboutOf = (o: Option) => (typeof o.about === 'function' ? o.about() : o.about);
export const shownIn = (part: PartId) => options.filter((o) => o.part === part && (o.when?.() ?? true));

// Case, accents and the dots of ё do not matter.
const plain = (s: string) => s.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/\u0131/g, 'i');
const cut = (s: string) => plain(s).split(/[\s.,:;!?()«»„“”"'’/|\u2013\u2014-]+/).filter(Boolean);
/** Thai, Chinese, Japanese and others may write words together. */
const joined = (s: string) => s.charCodeAt(0) >= 0xe00;

/** Settings for the query by categories, the closest first. */
export function findOptions(query: string) {
  const tokens = cut(query);
  if (!tokens.length) return [];
  const all = parts.flatMap(({ id, name }) =>
    shownIn(id).map((option) => {
      const about = aboutOf(option);
      // The closer to the name, the better.
      const fields = [t(option.name), `${option.head ? t(option.head) : ''} ${option.find ? t(option.find) : ''} ${option.kind === 'choose' ? option.choices().map((c) => c[1]).join(' ') : ''}`, t(name), about ? t(about) : ''];
      return { option, words: fields.map(cut) };
    }));
  const look = (fits: (word: string, token: string) => boolean) =>
    all.flatMap(({ option, words }) => {
      const ranks = tokens.map((token) => words.findIndex((field) => field.some((w) => fits(w, token))));
      return ranks.includes(-1) ? [] : [{ option, rank: Math.max(...ranks) }];
    });
  const short = (token: string, by: number) => token.slice(0, Math.max(3, token.length - by));
  // Beginnings of words, then any part of them, then other endings.
  const tries: ((word: string, token: string) => boolean)[] = [
    (w, q) => (joined(q) ? w.includes(q) : w.startsWith(q)),
    (w, q) => w.includes(q),
    (w, q) => w.startsWith(short(q, 1)),
    (w, q) => w.startsWith(short(q, 2)),
  ];
  for (const fits of tries) {
    const found = look(fits).sort((a, b) => a.rank - b.rank);
    if (!found.length) continue;
    const order = found.map((f) => f.option.part).filter((p, i, ps) => ps.indexOf(p) === i);
    return order.map((id) => ({ part: parts.find((p) => p.id === id)!, options: found.filter((f) => f.option.part === id).map((f) => f.option) }));
  }
  return [];
}
