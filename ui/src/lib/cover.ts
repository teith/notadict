// The first screen as a list of shapes. On Android the browser needs a second or more to start,
// and until then Sketch.kt draws the screen from this list. How everything looks is taken from the
// screen itself, when it is there and has changed. What its lists say changes far from there, even
// in the window over other apps, so they are laid out here without a screen. That window has a
// cover of its own: all that is around an article, with room for any word.
import { backend, type CoverName } from './backend';
import { bar, type ButtonId } from './bars.svelte';
import { edges } from './edges.svelte.ts';
import { favorites } from './favorites.svelte.ts';
import { group } from './groups.svelte';
import { t } from './i18n';
import { grips, icons } from './icons';
import { language } from './language.svelte';
import { ahead } from './learn.svelte';
import { cache, load, prefs, systemFont, tint, tiedMay } from './settings.svelte.ts';
import type { Tab } from './tabs';

/**
 * In CSS pixels, x and y after the kind. Colours are #aarrggbb, or empty for none. The y of a text is
 * its baseline, and `width` is what the browser has made of it: a system with other letters shows no
 * cover. In `room` the text ends with an ellipsis; 0 when it fits, below it when it is just cut off.
 * A 'word' is where the word goes that the window is opened for: x is where it begins, and the room is
 * below 0 when it runs to the left. Its text is only there to know the letters by. A 'hint' goes away
 * with the first letter that is typed. What is 'pale' is seen through as a whole. An 'end' is a box that
 * has its round corners at the left or at the right only. Sketch.kt knows this order too.
 */
type Box = [kind: 'box', x: number, y: number, w: number, h: number, round: number, fill: string, line: string, thick: number];
type End = [kind: 'end', x: number, y: number, w: number, h: number, round: number, fill: string, left: number];
type Fade = [kind: 'fade', x: number, y: number, w: number, h: number, from: number, first: string, to: number, last: string];
type Label = [kind: 'text' | 'word' | 'hint', x: number, y: number, text: string, size: number, weight: number, color: string, width: number, room: number];
type Picture = [kind: 'icon', x: number, y: number, size: number, path: string, color: string, mirrored: number];
type Pale = [kind: 'pale', x: number, y: number, w: number, h: number, opacity: number, shapes: Shape[]];
type Shape = Box | End | Fade | Label | Picture | Pale;
/** Where one can type before the page is there: what `left` and `right` tell is free. */
type Field = [x: number, y: number, w: number, h: number, left: number, right: number, color: string, rtl: number];

/** Shapes that go up and down together. */
interface Piece {
  shapes: Shape[];
  height: number;
}
/** One of many alike: its text, and what makes other texts look so. */
interface Sample {
  label: Label;
  font: string;
}
/** How the screen looks in one of the themes. */
interface Plan {
  /** What that depends on, and the window it was seen in. */
  of: string;
  place: string;
  width: number;
  height: number;
  scale: number;
  /** The same as `step` below. */
  step: number;
  edges: [top: number, bottom: number];
  /** Where the list begins when there are no tabs. */
  top: number;
  under: Shape[];
  head: Shape[];
  /** Missing when it stands at the bottom: the keyboard would cover it. A tap on it waits for the page then. */
  field?: Field;
  /** What stands around the field while one types. */
  ring?: Box;
  /** Measured from the lower edge. */
  foot: Shape[];
  /** How far the bar down there reaches, and what is behind a row that a finger is on. */
  low: number;
  soft: string;
  /** The button for words to repeat. Their number is its last text. */
  idea?: Piece & Sample;
  hint?: Piece;
  row?: Sample & { height: number; pad: number; room: number };
  /** At the bottom it is measured from the lower edge, and tabs end where the block does. */
  strip?: Sample & { low: boolean; top: number; height: number; chip: Box; side: number; gap: number; most: number; plus: Shape[] };
  /** In place of recent words when there are none. */
  empty?: Shape[];
}
/** What a tap opens before the page is there: a tab, or, with 0, a recent word. */
type Choice = [x: number, y: number, w: number, h: number, word: string, tab: number];
/** Grows with every change of what is kept. Sketch.kt reads the same one only. */
const FORMAT = 7;

const px = (css: string) => parseFloat(css) || 0;
const short = (n: number) => Math.round(n * 1e4) / 1e4;

function ink(css: string) {
  const [r, g, b, a = 1] = (css.match(/[\d.]+/g) ?? [0, 0, 0, 0]).map(Number);
  const alpha = Math.round(a * 255);
  return alpha ? '#' + [alpha, r, g, b].map((n) => Math.round(n).toString(16).padStart(2, '0')).join('') : '';
}
/** Backgrounds that go from one colour to another, one of the two being clear. */
function fades(css: string, x: number, y: number, w: number, h: number): Fade[] {
  const part = '(rgba?\\([^)]*\\))((?: calc\\([^)]*\\)| [\\d.]+%)?)';
  const all = css.match(new RegExp(`linear-gradient\\(${part}, ${part}\\)`, 'g'));
  if (!all) throw new Error(css);
  return all.map((one) => {
    const [, a, from, b, to] = one.match(new RegExp(`${part}, ${part}`))!;
    const at = (stop: string, or: number) => (stop ? (h * px(stop.match(/[\d.]+(?=%)/)?.[0] ?? '')) / 100 + px((stop.match(/(- ?)?[\d.]+(?=px)/)?.[0] ?? '').replace(' ', '')) : or);
    const [first, last] = [ink(a), ink(b)];
    return ['fade', x, y, w, h, short(at(from, 0)), first || '#00' + last.slice(3), short(at(to, h)), last || '#00' + first.slice(3)];
  });
}

/** Large letters chosen in the system make every size larger, also those that were measured. */
let zoom = 1;
/** The browser puts boxes and lines of text on whole pixels: of the screen, or, before 2021 or so, of its own. */
let step = 1;
/** A line around a box is drawn with whole ones too, whatever room it has. */
const thickness = (css: string) => px(css) && short(Math.max(1, Math.floor(px(css) / step + 0.01)) * step);
const fontOf = (s: CSSStyleDeclaration) => `${s.fontWeight} ${px(s.fontSize) / zoom}px/${px(s.lineHeight) / px(s.fontSize) || 'normal'} ${s.fontFamily}`;
const fonts = new Map<string, { low: number; tall: number }>();
/** How far below the top of a text its baseline is, and how high the text is. */
function letters(font: string) {
  let found = fonts.get(font);
  if (!found) {
    const probe = hidden();
    probe.style.font = font;
    probe.innerHTML = 'x<i style="display:inline-block"></i>';
    const text = rectOf(probe.firstChild!);
    fonts.set(font, (found = { low: probe.lastElementChild!.getBoundingClientRect().bottom - text.top, tall: text.height }));
    probe.remove();
  }
  return found;
}
/** A place to try things out of sight. */
function hidden() {
  const el = document.createElement('div');
  el.style.cssText = 'position:absolute;top:0;left:0;visibility:hidden;white-space:nowrap';
  return document.body.appendChild(el);
}
function rectOf(node: Node, from = 0, to?: number) {
  const range = document.createRange();
  range.selectNodeContents(node);
  if (to !== undefined) {
    range.setStart(node, from);
    range.setEnd(node, to);
  }
  return range.getBoundingClientRect();
}

/** A text of the page, line by line. */
function write(node: Text, s: CSSStyleDeclaration): Label[] {
  const { low, tall } = letters(fontOf(s));
  const label = (text: string, r: DOMRect): Label =>
    ['text', short(r.left), short(r.top + low), text.replace(/\s+/g, ' ').trim(), px(s.fontSize), px(s.fontWeight), ink(s.color), short(r.width), 0];
  const all = rectOf(node), el = node.parentElement!;
  if (all.height < tall * 1.5) {
    const room = el.getBoundingClientRect().width - px(s.paddingLeft) - px(s.paddingRight) - 2 * px(s.borderLeftWidth), cut = s.textOverflow === 'ellipsis' && all.width > room + 0.5;
    return [[...label(node.data, all).slice(0, 8), cut ? short(room) : 0] as Label];
  }
  const lines: { from: number; to: number; top: number }[] = [];
  for (let i = 0; i < node.length; i++) {
    const { top, width } = rectOf(node, i, i + 1), last = lines[lines.length - 1];
    // A space at the end of a line takes no room.
    if (last && (!width || Math.abs(last.top - top) < 2)) last.to = i + 1;
    else if (width) lines.push({ from: i, to: i + 1, top });
  }
  return lines.map(({ from, to }) => label(node.data.slice(from, to), rectOf(node, from, to)));
}

/** What is seen of an element, `but` for some of its parts. It fails on what it does not know: no cover is better than a wrong one. */
function trace(el: Element, but: Element[] = []): Shape[] {
  const s = getComputedStyle(el);
  if (s.display === 'none' || s.visibility === 'hidden' || but.includes(el)) return [];
  const { left, top, width, height } = el.getBoundingClientRect();
  const [x, y, w, h] = [left, top, width, height].map(short), shapes = inside(el, s, but, x, y, w, h);
  return +s.opacity < 1 && shapes.length ? [['pale', x, y, w, h, +s.opacity, shapes]] : shapes;
}
/** Something with round ends cuts off what lies in one of them. */
function endOf(el: Element, x: number, w: number) {
  const around = el.parentElement!, s = getComputedStyle(around), line = px(s.borderTopWidth), round = px(s.borderTopLeftRadius) - line;
  if (s.overflowX !== 'hidden' || round <= 0) return;
  const { left, right } = around.getBoundingClientRect(), [a, b] = [x - left - line, right - line - x - w].map((gap) => gap < round / 2);
  if (a !== b) return { round, left: a ? 1 : 0 };
}
function inside(el: Element, s: CSSStyleDeclaration, but: Element[], x: number, y: number, w: number, h: number): Shape[] {
  if (el instanceof SVGElement) {
    const path = el.firstElementChild!;
    // Nearly all of them are drawn on 24 by 24, and the rest are counted as if they were.
    const size = short((w * 24) / (el as SVGSVGElement).viewBox.baseVal.width);
    return [['icon', x, y, size, path.getAttribute('d')!, ink(s.fill), s.transform.startsWith('matrix(-1') ? 1 : 0]];
  }
  const shapes: Shape[] = [];
  const fill = ink(s.backgroundColor), thick = thickness(s.borderTopWidth), line = thick ? ink(s.borderTopColor) : '';
  // The first of them is above the others.
  const shades = s.boxShadow === 'none' ? [] : s.boxShadow.split(/, (?=rgb)/).reverse();
  if (fill || line || shades.length) {
    const [a, b] = [px(s.borderTopLeftRadius), px(s.borderTopRightRadius)];
    let round = Math.max(a, b);
    // A tab at the edge of the screen goes on behind it.
    if (a !== b) [x, w] = [a ? x : x - round, w + round];
    round = Math.min(round, w / 2, h / 2);
    for (const shade of shades) {
      const [, color, ...at] = shade.match(/^(rgba?\([^)]*\)) (-?[\d.]+)px (-?[\d.]+)px 0px (-?[\d.]+)px$/) ?? [], [dx, dy, more] = at.map(Number);
      if (!color) throw new Error(shade);
      shapes.push(['box', short(x + dx - more), short(y + dy - more), short(w + 2 * more), short(h + 2 * more), Math.max(0, round + more), ink(color), '', 0]);
    }
    const end = !round && !line && endOf(el, x, w);
    if (end) shapes.push(['end', x, y, w, h, end.round, fill, end.left]);
    else if (fill || line) shapes.push(['box', x, y, w, h, round, fill, line, thick]);
  }
  // Between two parts of something there is a line on one side only.
  for (const [width, color, left] of thick ? [] : [[s.borderLeftWidth, s.borderLeftColor, true], [s.borderRightWidth, s.borderRightColor, false]] as const) {
    const w1 = thickness(width);
    if (w1) shapes.push(['box', left ? x : short(x + w - w1), y, w1, h, 0, ink(color), '', 0]);
  }
  if (s.backgroundImage !== 'none') shapes.push(...fades(s.backgroundImage, x, y, w, h));
  if (el instanceof HTMLInputElement) {
    const { low, tall } = letters(fontOf(s)), start = px(s.paddingLeft), end = px(s.paddingRight), room = w - start - end;
    // As in App.svelte. Older browsers give the colour of the input itself when asked for `::placeholder`.
    const pen = hidden();
    pen.style.color = el.value ? s.color : 'var(--dim)';
    const [{ lines: [text] }] = lay([el.placeholder], { label: ['text', 0, 0, '', 0, 0, ink(getComputedStyle(pen).color), 0, 0], font: fontOf(s) });
    pen.remove();
    text[1] = short(language.rtl ? x + w - end - Math.min(room, text[7]) : x + start);
    text[2] = short(y + (h - tall) / 2 + low);
    // Here the end is simply not seen.
    if (text[7] > room) text[8] = -short(room);
    if (el.value) [text[0], text[1], text[8]] = language.rtl ? ['word', short(x + w - end), -short(room)] : ['word', short(x + start), short(room)];
    else text[0] = 'hint';
    shapes.push(text);
  }
  for (const child of Array.from(el.childNodes)) {
    if (child instanceof Element) shapes.push(...trace(child, but));
    else if (child instanceof Text && child.data.trim()) shapes.push(...write(child, s));
  }
  return shapes;
}

const moved = (shapes: Shape[], x: number, y: number): Shape[] => shapes.map((s) => {
  const [kind, left, top, ...rest] = s as unknown as [string, number, number, ...unknown[]];
  if (s[0] === 'pale') rest[3] = moved(s[6], x, y);
  return [kind, short(left + x), short(top + y), ...rest] as unknown as Shape;
});

/** Texts that look as the sample does, from their own corner: only the browser knows where it breaks them, and how high that is. */
function lay(texts: string[], { label, font }: Sample, room = 0): { lines: Label[]; height: number }[] {
  const sheet = hidden();
  for (const text of texts) {
    const el = sheet.appendChild(document.createElement('div'));
    el.style.cssText = room ? `white-space:normal;overflow-wrap:anywhere;width:${room}px` : 'position:absolute';
    el.style.font = font;
    el.textContent = text;
  }
  const all = Array.from(sheet.children).map((el) => {
    const { top, height } = el.getBoundingClientRect(), lines = write(el.firstChild as Text, getComputedStyle(el));
    return { height, lines: lines.map((l) => [...l.slice(0, 2), short(l[2] - top), ...l.slice(3, 6), label[6], ...l.slice(7)] as unknown as Label) };
  });
  sheet.remove();
  return all;
}

/** How this browser counts. To be called before a look at the screen. */
function gauge() {
  fonts.clear();
  const probe = hidden(), s = getComputedStyle(probe);
  probe.style.cssText += `font-size:100px;width:${1.5 / 64}px`;
  zoom = px(s.fontSize) / 100;
  // It counts in 64ths of what it takes for a pixel.
  step = Math.abs(probe.getBoundingClientRect().width - 1 / 64) < 1e-5 ? 1 : 1 / devicePixelRatio;
  probe.remove();
}
/** Parts of the app, `up` from where they are. */
const shapesOf = (what: string, up: number, draw = (el: Element) => trace(el)) =>
  Array.from(document.querySelectorAll(`.app > ${what}`)).reduce<Shape[]>((shapes, el) => shapes.concat(moved(draw(el), 0, -up)), []);
/** The field as it is for somebody who types. The way back from there takes a bit more room than the lens at home. */
function fieldOf(form: Element): Pick<Plan, 'field' | 'ring'> {
  const input = form.querySelector('input')!, s = getComputedStyle(input), wide = (what: string) => (form.querySelector(what) ?? form.querySelector('.icon')!).getBoundingClientRect().width;
  const [a, b] = [input, form].map((el) => el.getBoundingClientRect()), more = wide('.icon') - wide('.lens'), thick = 2;
  return {
    field: [short(a.left + (language.rtl ? 0 : more)), short(a.top), short(a.width - more), short(a.height), px(s.paddingLeft), px(s.paddingRight), ink(s.color), language.rtl ? 1 : 0],
    ring: ['box', short(b.left - thick), short(b.top - thick), short(b.width + 2 * thick), short(b.height + 2 * thick), px(getComputedStyle(form).borderTopLeftRadius) + thick, '', tone('--m3-primary'), thick],
  };
}
function tone(name: string) {
  const pen = hidden();
  pen.style.color = `var(${name})`;
  const color = ink(getComputedStyle(pen).color);
  pen.remove();
  return color;
}
/** What stands at the lower edge, wherever that is. */
const feet = (edge: number, draw?: (el: Element) => Shape[]) => ['.up', '.down', '.fade', '.foot > .dock', '.foot > :not(.dock) > footer'].reduce<Shape[]>((shapes, what) => shapes.concat(shapesOf(what, edge, draw)), []);

/** Takes the look from the screen. For lists that are empty now there may be something from before. */
function look(of: string, place: string, before?: Plan): Plan {
  gauge();
  const app = document.querySelector('.app')!, field = app.querySelector('.top form'), list = app.querySelector('.list')!, strip = app.querySelector('.strip');
  const box = (el: Element) => el.getBoundingClientRect();
  const sample = (el: Element, up: number): Sample => {
    const s = getComputedStyle(el), [label] = moved(write(el.lastChild as Text, s), 0, -up) as Label[];
    return { label, font: fontOf(s) };
  };
  const piece = (el: Element): Piece => ({ shapes: moved(trace(el), 0, -box(el).top), height: short(box(el.nextElementSibling!).top - box(el).top) });
  let top = box(list.firstElementChild!).top + list.scrollTop;

  const plan: Plan = {
    ...(before?.of === of && before.place === place ? before : {}),
    of, place,
    width: innerWidth,
    height: prefs.keyboard ? screen.height : innerHeight,
    scale: devicePixelRatio,
    step,
    edges: [edges.top, edges.bottom],
    top: 0,
    under: shapesOf('.top > .fade', 0),
    head: shapesOf('.top header', 0).concat(shapesOf('.top .kinds', 0)),
    ...(field ? fieldOf(field) : { field: undefined, ring: undefined }),
    foot: prefs.keyboard ? [] : feet(innerHeight, (el) => trace(el, strip ? [strip] : [])),
    low: prefs.keyboard ? 0 : short(innerHeight - box(app.querySelector('.dock') ?? app.querySelector('footer')!).top),
    soft: tone('--soft'),
  };
  const idea = list.querySelector('.ideas:not(.first)'), hint = list.querySelector('.hint');
  if (idea) plan.idea = { ...piece(idea), ...sample(idea.querySelector('small')!, 0) };
  if (hint) {
    plan.hint = piece(hint);
    const row = Array.from(list.querySelectorAll('.word')).find((el) => write(el.firstChild!.firstChild as Text, getComputedStyle(el.firstElementChild!)).length < 2)!;
    const s = getComputedStyle(row), text = row.firstElementChild!;
    plan.row = {
      ...sample(text, box(text).top),
      height: px(s.minHeight), pad: px(s.paddingTop) + px(s.paddingBottom), room: short(box(text).width),
    };
    plan.row.label[1] = short(box(text).left);
  } else {
    plan.empty = Array.from(list.children).filter((el) => el !== idea).reduce<Shape[]>((shapes, el) => shapes.concat(moved(trace(el), 0, -top - (idea ? plan.idea!.height : 0))), []);
  }
  if (strip) {
    const [tab, next] = Array.from(strip.children).map(box), corner = strip.scrollLeft, plus = strip.querySelector('.new')!;
    const text = strip.querySelector('.open')!, s = getComputedStyle(strip.children[0]), { top: from, height } = box(strip), low = !!strip.closest('.foot');
    const [chip] = moved(trace(strip.children[0]), corner, -from) as [Box];
    plan.strip = {
      ...sample(text, from), chip, low, top: short(low ? from - innerHeight : from), height,
      side: px(s.borderLeftWidth) + px(getComputedStyle(text).paddingLeft),
      gap: short(language.rtl ? tab.left - next.right : next.left - tab.right),
      most: px(s.maxWidth),
      plus: moved(trace(plus), -box(plus).left, -from),
    };
    if (!low) {
      top -= height;
      plan.under = plan.under.map((s) => lower(s, -height));
    }
  }
  plan.top = short(top);
  return plan;
}
/** The shade under the bars reaches as far as they do. */
const lower = (s: Shape, by: number) => (s[0] === 'fade' ? [...s.slice(0, 4), s[4] + by, s[5] + by, s[6], s[7] + by, s[8]] : [...s.slice(0, 4), (s as Box)[4] + by, ...s.slice(5)]) as unknown as Shape;

/** The strip of tabs as far as it is seen, from its own top. */
function stripOf(tabs: Tab[], { chip, side, gap, most, plus, low, top, ...sample }: NonNullable<Plan['strip']>, width: number, choices: Choice[]) {
  const shapes: Shape[] = [], { rtl } = language, { label } = sample;
  // From the side where people begin to read.
  let at = rtl ? width - chip[1] - chip[3] : chip[1];
  const end = low ? width - at : Infinity;
  /** `seen` is what the end of the strip leaves of it. */
  const put = (w: number, what: (x: number, seen: number) => Shape[]) => {
    const seen = Math.min(w, end - at);
    if (at < width && seen > 0) shapes.push(...what(rtl ? width - at - seen : at, seen));
    at += w + gap;
  };
  lay(tabs.slice(0, Math.ceil(width / (2 * side + gap))).map((t) => t.word), sample).forEach(({ lines: [text] }, i) => {
    const w = Math.min(most, text[7] + 2 * side), room = w - 2 * side;
    put(w, (x, seen) => {
      choices.push([short(x), short(top + chip[2]), short(seen), chip[4], tabs[i].word, tabs[i].id]);
      const box = [...chip.slice(0, 1), short(x), chip[2], short(seen), ...chip.slice(4)] as unknown as Box, left = seen - side;
      if (left < Math.min(room, text[7])) return left > 0 && !rtl ? [box, ['text', short(x + side), label[2], ...text.slice(3, 8), -short(left)] as unknown as Label] : [box];
      return [box, [...text.slice(0, 1), short(x + side), label[2], ...text.slice(3, 8), text[7] > room + 0.5 ? room : 0] as unknown as Label];
    });
  });
  const whole = (plus[0] as Box)[3];
  put(whole, (x, seen) => moved(seen < whole ? [[...plus[0].slice(0, 3), seen, ...plus[0].slice(4)] as unknown as Box] : plus, x, 0));
  return shapes;
}
/** The button with another number on it. */
function ideaOf(count: number, { shapes, ...sample }: NonNullable<Plan['idea']>): Shape[] {
  const [{ lines: [text] }] = lay([String(count)], sample), more = short(text[7] - sample.label[7]), back = language.rtl ? more : 0;
  return shapes.map((s, i) => (i === shapes.length - 1 ? [s[0], s[1] - back, s[2], ...text.slice(3)] : i ? s : [s[0], s[1] - back, s[2], (s as Box)[3] + more, ...s.slice(4)]) as unknown as Shape);
}
/** More changes of the number than this are not foreseen. */
const DAYS = 12;

/** The screen as Sketch.kt reads it. Missing when something of it has never been seen. */
function drawing(plan: Plan, recent: string[], tabs: Tab[], signs: object) {
  // It counts in such parts of them.
  const unit = plan.step / 64, whole = (n: number) => Math.floor(n / unit + 0.01) * unit;
  const { row, hint, idea, empty, strip } = plan, extra = !tabs.length || strip?.low ? 0 : strip?.height;
  if (extra === undefined || !(recent.length ? hint : empty)) return '';
  const from = plan.top + extra, list = moved(recent.length ? hint!.shapes : empty!, 0, from), choices: Choice[] = [];
  if (recent.length) {
    const { height, pad, room, label } = row!;
    let y = from + hint!.height;
    lay(recent.slice(0, Math.ceil((plan.height - y) / height)), row!, room).forEach(({ lines, height: own }, i) => {
      const all = Math.max(height, own + pad);
      list.push(...moved(lines, label[1], y + whole((all - own) / 2)));
      choices.push([0, short(y), plan.width, short(all), recent[i], 0]);
      y += all;
    });
  }
  const stripFrom = (top: number) => moved(stripOf(tabs, { ...strip!, top }, plan.width, choices), 0, top);
  const bars = [
    ...plan.under.map((s) => lower(s, extra)), ...plan.head,
    ...(extra ? stripFrom(strip!.top) : []),
    ...moved(plan.foot, 0, plan.height),
    ...(tabs.length && strip!.low ? stripFrom(plan.height + strip!.top) : []),
  ];
  // The number of words to repeat grows with every day that nobody repeats them. The list stands lower when there are any.
  const days = ahead().slice(0, DAYS + 1).map(([day, count], i) => (i === DAYS || (count && !idea) ? [day] : count ? [day, idea!.height, moved(ideaOf(count, idea!), 0, from)] : [day, 0, []]));
  return JSON.stringify({ ...signs, width: plan.width, height: plan.height, scale: plan.scale, step: plan.step, top: plan.edges[0], bottom: plan.edges[1], still: prefs.reader, keyboard: prefs.keyboard, free: prefs.keyboard, field: plan.field, ring: plan.ring, low: short(plan.height - plan.low), soft: plan.soft, choices, list, bars, days });
}

/** What was written last. */
const written: Partial<Record<CoverName, string>> = {};
function put(name: CoverName, text: string) {
  if (written[name] !== text) backend.cover!(name, (written[name] = text));
}
/**
 * Brings the covers up to date. `seen` is the theme on the screen, when the whole of it is there as
 * after a start: nothing is open, chosen or typed. Without dictionaries it is another screen, and with
 * the keyboard right at the start too: the one for searching, as far as the keyboard, however high that is.
 */
export function cover(recent: string[], tabs: Tab[], bare: boolean, seen?: 'light' | 'dark') {
  const plans = load<Partial<Record<string, Plan>>>('cover', {}), { mark } = backend.first!.start, main = bar('main');
  const { keyboard } = prefs, strip = prefs.tabs !== 'cards' && !keyboard ? tabs : [];
  const of = (dark: boolean) => JSON.stringify([FORMAT, tint(dark), language.code, systemFont, main, prefs.reader, prefs.captions, prefs.arrows, prefs.groups.length > 0 || !!prefs.inLang, group()?.name, prefs.tabs, keyboard, prefs.searchLow,
    // Their number may be seen, the help is offered until somebody has read it, and the hint goes after the first words.
    (prefs.tabs === 'cards' || main.includes('tabs')) && tabs.length,
    // The block at the bottom is higher with them.
    prefs.tabs === 'low' && !!strip.length, !recent.length && [load('helped', false), load('tried', 0)]]);
  // Another way round the app is rarely opened, and there is one cover only.
  if (seen && !bare && (keyboard ? screen.height : innerHeight) > innerWidth && document.fonts?.status !== 'loading') {
    const plan = plans[seen], now = of(seen === 'dark'), place = JSON.stringify([innerWidth, keyboard || innerHeight, devicePixelRatio, edges, mark]);
    if (plan?.of !== now || plan.place !== place || (strip.length && !plan.strip) || (ahead()[0][1] && !plan.idea) || !(recent.length ? plan.hint : plan.empty)) {
      try {
        plans[seen] = look(now, place, plan);
      } catch (e) {
        delete plans[seen];
        console.warn(e);
      }
      cache('cover', plans);
    }
  }
  for (const night of [false, true]) {
    const theme = prefs.theme || (night ? 'dark' : 'light'), plan = plans[theme];
    put(night ? 'night' : 'day', !bare && plan?.of === of(theme === 'dark') ? drawing(plan, recent, strip, { format: FORMAT, mark, paper: load<Record<string, string>>('paper', {})[theme], group: prefs.group, name: group()?.name ?? t('groupEvery') }) : '');
  }
}

// ---- the popup

/** What is seen around an article there. */
interface Rim {
  of: string;
  place: string;
  sketch: object;
}
/** Grip.svelte, which only a small window has. */
const GRIP = 'button:first-child';
/** Such a window stands where there is room, and may be of any height. Arrows at its sides depend on that. */
const free = () => !prefs.arrows && !!document.querySelector(`.app > ${GRIP}`);

/** What would be seen of an element that is a bit different. */
function changed(el: Element, change: (twin: HTMLElement) => void) {
  const twin = el.cloneNode(true) as HTMLElement, { left, top, width, height } = el.getBoundingClientRect();
  change(twin);
  Object.assign(twin.style, { position: 'absolute', width: `${width}px`, height: `${height}px` });
  el.parentElement!.appendChild(twin);
  const own = twin.getBoundingClientRect(), shapes = moved(trace(twin), left - own.left, top - own.top);
  twin.remove();
  return shapes;
}
/** `idle` tells which buttons have nothing to do when no dictionary has the word. */
function rim(idle: (id: ButtonId) => boolean): Rim['sketch'] {
  gauge();
  const app = document.querySelector('.app')!, { height } = app.getBoundingClientRect(), [grip] = shapesOf(GRIP, 0);
  const stars = Array.from(app.querySelectorAll('.star')), but = (el: Element) => trace(el, stars);
  const all = (where: string, up: number, on: boolean) =>
    stars.filter((el) => el.closest(where)).reduce<Shape[]>((shapes, el) => shapes.concat(moved(changed(el, (twin) => {
      twin.classList.toggle('on', on);
      twin.querySelector('path')!.setAttribute('d', on ? icons.starred : icons.star);
    }), 0, -up)), []);
  const without = (el: Element) => changed(el, (twin) => {
    Array.from(twin.querySelectorAll<HTMLButtonElement>('[data-id]')).forEach((b) => (b.disabled = idle(b.dataset.id as ButtonId)));
    if (twin.matches('header')) twin.querySelector('.star')?.remove();
  });
  const head = (draw: (el: Element) => Shape[]) => shapesOf('.top > .fade', 0).concat(shapesOf('.top header', 0, draw));
  const cross = app.querySelector('.top .icon')!.getBoundingClientRect();
  return {
    width: innerWidth, height: short(height), free: free(), scale: devicePixelRatio, step, top: edges.top, bottom: edges.bottom, still: prefs.reader,
    head: head(but), foot: feet(height, but),
    // Those of a word that is not kept, and of one that is.
    stars: [false, true].map((on) => ({ head: all('.top', 0, on), foot: all('footer', height, on) })),
    // All of it for a word that no dictionary has.
    missing: { head: head(without), foot: feet(height, (el) => (el.matches('footer') ? without(el) : trace(el))) },
    // When the window stands at the bottom, and at the top. On the whole screen it has none.
    grip: grip ? [grips.bottom, grips.top].map((way) => [...grip.slice(0, 4), way, ...grip.slice(5)]) : [],
    // Where a tap closes it.
    close: [cross.left, cross.top, cross.width, cross.height].map(short),
  };
}
/** More of them are not worth reading at every start. */
const KEPT = 1000;

/** The same for the popup. `seen` is the theme when nothing is there but the word that the window was opened for. */
export function coverWord(bare: boolean, idle: (id: ButtonId) => boolean, seen?: 'light' | 'dark') {
  const plans = load<Partial<Record<string, Rim>>>('coverWord', {}), { mark } = backend.first!.start;
  const of = (dark: boolean) => JSON.stringify([FORMAT, tint(dark), language.code, systemFont, bar('top'), bar('bottom'), prefs.reader, prefs.captions, prefs.arrows, prefs.groups.length > 0 || !!prefs.inLang, prefs.group, group()?.name,
    prefs.scale <= 50, prefs.scale >= 300, tiedMay()]);
  if (seen && !bare && screen.height > screen.width && document.fonts?.status !== 'loading') {
    const now = of(seen === 'dark'), place = JSON.stringify([innerWidth, free() || innerHeight, devicePixelRatio, edges, mark]);
    if (plans[seen]?.of !== now || plans[seen].place !== place) {
      try {
        plans[seen] = { of: now, place, sketch: rim(idle) };
      } catch (e) {
        delete plans[seen];
        console.warn(e);
      }
      cache('coverWord', plans);
    }
  }
  const kept = Array.from(new Set(favorites.folders.flatMap((f) => f.words))).slice(0, KEPT);
  for (const night of [false, true]) {
    const theme = prefs.theme || (night ? 'dark' : 'light'), plan = plans[theme];
    put(night ? 'word-night' : 'word-day', !bare && plan?.of === of(theme === 'dark') ? JSON.stringify({ format: FORMAT, mark, paper: load<Record<string, string>>('paper', {})[theme], ...plan.sketch, kept }) : '');
  }
}
