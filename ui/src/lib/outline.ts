// Lines as shapes to be filled, which look the same: what a round pen leaves on its way.
//
// The first picture of the app waits until the graphics chip has built a program for each kind of
// thing on it. Lines take three or four of them, and small shapes that are filled none of their own.
// Six lines on one layer also make the browser paint all of it with four samples for each dot.
// All this is worked out once, when the app is built: see vite.config.ts.

type Point = [x: number, y: number];
const add = (a: Point, b: Point, times = 1): Point => [a[0] + b[0] * times, a[1] + b[1] * times];
const less = (a: Point, b: Point) => add(a, b, -1);
const cross = (a: Point, b: Point) => a[0] * b[1] - a[1] * b[0];
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1];
const size = (a: Point) => Math.hypot(...a);
const unit = (a: Point) => add([0, 0], a, 1 / size(a));
/** To the left of whoever goes this way: y grows downwards. */
const left = ([x, y]: Point): Point => [y, -x];
const angle = ([x, y]: Point) => Math.atan2(y, x);

/** A command of a path, as l and c have them. It ends at its last point. */
type Command = Point[];
/** A line, an arc or a curve. */
interface Step {
  from: Point;
  to: Point;
  /** Which way it goes at its two ends. */
  begins: Point;
  ends: Point;
  /** How long it is, if it is a line. */
  length?: number;
  back(): Step;
  /** What goes along it on its left, so far away. */
  beside(away: number): Command[];
}

function line(from: Point, to: Point): Step {
  const way = unit(less(to, from));
  return { from, to, begins: way, ends: way, length: size(less(to, from)), back: () => line(to, from), beside: (away) => [[add(to, left(way), away)]] };
}

const on = (middle: Point, r: number, angle: number) => add(middle, [Math.cos(angle), Math.sin(angle)], r);
/** Along a circle from one angle to another, clockwise when they grow. A curve is as good as an arc for a quarter of it. */
function round(middle: Point, r: number, a: number, b: number): Command[] {
  const parts = Math.ceil((Math.abs(b - a) / Math.PI) * 2 - 1e-6), part = (b - a) / parts, reach = (4 / 3) * Math.tan(part / 4) * r;
  return Array.from({ length: parts }, (_, i) => {
    const [from, to] = [i, i + 1].map((n) => on([0, 0], 1, a + part * n)), at = (p: Point) => add(middle, p, r);
    return [add(at(from), left(from), -reach), add(at(to), left(to), reach), at(to)];
  });
}

function arc(middle: Point, r: number, a: number, b: number): Step {
  const turn = Math.sign(b - a), way = (angle: number) => left(on([0, 0], -turn, angle));
  return {
    from: on(middle, r, a), to: on(middle, r, b), begins: way(a), ends: way(b),
    back: () => arc(middle, r, b, a),
    // On the inner side of a small one there is nothing.
    beside: (away) => r + away * turn > 0 ? round(middle, r + away * turn, a, b) : [],
  };
}

function curve(a: Point, b: Point, c: Point, d: Point): Step {
  const mix = (t: number, points: Point[]): Point => points.length > 1 ? mix(t, points.slice(1).map((p, i) => add(points[i], less(p, points[i]), t))) : points[0];
  const speeds = [less(b, a), less(c, b), less(d, c)], turns = [less(speeds[1], speeds[0]), less(speeds[2], speeds[1])];
  const speed = (t: number) => add([0, 0], mix(t, speeds), 3), turn = (t: number) => add([0, 0], mix(t, turns), 6);
  return {
    from: a, to: d, begins: unit(speed(0)), ends: unit(speed(1)),
    back: () => curve(d, c, b, a),
    beside(away) {
      const at = (t: number) => add(mix(t, [a, b, c, d]), left(unit(speed(t))), away);
      // The outer side of a bend is longer than the inner one.
      const flow = (t: number) => add([0, 0], speed(t), 1 + (away * cross(speed(t), turn(t))) / size(speed(t)) ** 3);
      const part = (t: number, u: number): Command[] => {
        const all = [at(t), add(at(t), flow(t), (u - t) / 3), add(at(u), flow(u), (t - u) / 3), at(u)];
        const fits = [0.25, 0.5, 0.75].every((x) => size(less(mix(x, all), at(t + (u - t) * x))) < 0.01);
        return fits ? [all.slice(1)] : [...part(t, (t + u) / 2), ...part((t + u) / 2, u)];
      };
      return part(0, 1);
    },
  };
}

/** The lines of a path, each as it is drawn in one go. */
function read(path: string) {
  const words = path.match(/[a-z]|-?(\d+\.?\d*|\.\d+)/gi)!, all: { steps: Step[]; closed: boolean }[] = [];
  let at: Point = [0, 0], start = at, bend = at, name = '';
  const next = () => Number(words.shift()), own = () => name >= 'a';
  const point = (): Point => add(own() ? at : [0, 0], [next(), next()]);
  const go = (to: Point, step?: Step) => {
    if (step || size(less(to, at)) > 1e-6) all[all.length - 1].steps.push(step ?? line(at, to));
    at = to;
  };
  while (words.length) {
    if (/[a-z]/i.test(words[0])) name = words.shift()!;
    const kind = name.toLowerCase();
    if (kind === 'm') {
      at = start = point();
      all.push({ steps: [], closed: false });
      name = own() ? 'l' : 'L';
    } else if (kind === 'l') go(point());
    else if (kind === 'h') go([next() + (own() ? at[0] : 0), at[1]]);
    else if (kind === 'v') go([at[0], next() + (own() ? at[1] : 0)]);
    else if (kind === 'c' || kind === 's') {
      // The second kind goes on as the curve before it has ended.
      const b = kind === 'c' ? point() : add(at, less(at, bend)), c = (bend = point()), d = point();
      go(d, curve(at, b, c, d));
    } else if (kind === 'a') {
      // Only circles, which have no use for another radius and a slope.
      const [r, , , large, clockwise] = [next(), next(), next(), next(), next()], to = point(), half = add([0, 0], less(to, at), 0.5);
      const middle = add(add(at, half), left(unit(half)), Math.sqrt(Math.max(0, r * r - dot(half, half))) * (large === clockwise ? 1 : -1));
      const [a, b] = [at, to].map((p) => angle(less(p, middle)));
      go(to, arc(middle, Math.max(r, size(half)), a, b + (clockwise ? (b < a ? 2 : 0) : b > a ? -2 : 0) * Math.PI));
    } else if (kind === 'z') {
      go(start);
      all[all.length - 1].closed = true;
    } else throw new Error(path);
  }
  return all;
}

/** What goes along a way on its left, all around: the way comes back to where it began. */
function around(steps: Step[], away: number) {
  const begins = steps.map((s) => add(s.from, left(s.begins), away)), sides = steps.map((s) => s.beside(away));
  if (!sides.some((s) => s.length)) return '';
  steps.forEach((step, i) => {
    const j = (i + 1) % steps.length, next = steps[j], turn = cross(step.ends, next.begins), same = dot(step.ends, next.begins);
    // Around the outer side of a corner, and around an end, the pen leaves an arc.
    if (turn > 1e-6 || same < -1 + 1e-6) {
      const from = angle(left(step.ends));
      sides[i].push(...round(step.to, away, from, from + Math.abs(Math.atan2(turn, same))));
    }
    // On the inner side the ways beside two lines meet earlier. Others go on inside of what is filled.
    const early = (away * -turn) / (1 + same);
    if (turn < -1e-6 && early < Math.min(step.length ?? 0, next.length ?? 0)) sides[i] = [[(begins[j] = add(begins[j], next.begins, early))]];
  });
  return write(begins[0], sides.flatMap((s, i) => [[begins[i]], ...s]));
}

const digits = (n: number) => Math.round(n * 100) / 100 || 0;
/** A closed path, as short as it can be with two digits after the point. */
function write(start: Point, way: Command[]) {
  const first = start.map(digits) as Point;
  let text = '', last = '', at = first, bend: Point | undefined;
  const put = (name: string, numbers: number[]) => {
    numbers.map((n) => String(n).replace(/^(-?)0\./, '$1.')).forEach((n, i) => {
      if (!i && name !== last) text += name;
      else if (n[0] !== '-' && !(n[0] === '.' && /\.\d*$/.test(text))) text += ' ';
      text += n;
    });
    last = name;
  };
  put('M', first);
  way.forEach((command, i) => {
    const points = command.map((p) => p.map(digits) as Point), to = points[points.length - 1], [x, y] = less(to, at).map(digits);
    if (points.length > 1) {
      // Most of them go on as the one before has ended.
      const smooth = bend && size(less(add(points[0], bend), add(at, at))) < 0.02;
      put(smooth ? 's' : 'c', points.slice(smooth ? 1 : 0).flatMap((p) => less(p, at).map(digits)));
    } else if (!x && !y) return;
    // The line back to the start is drawn anyway.
    else if (i < way.length - 1 || size(less(to, first))) put(!y ? 'h' : !x ? 'v' : 'l', [x, y].filter(Boolean));
    bend = points[points.length - 2];
    at = to;
  });
  return text + 'z';
}

/** What a round pen so thick leaves along the lines of a path. The parts of it may cover each other. */
export const outline = (path: string, thick: number) => read(path).map(({ steps, closed }) => {
  const back = steps.map((s) => s.back()).reverse();
  return (closed ? [steps, back] : [[...steps, ...back]]).map((way) => around(way, thick / 2)).join('');
}).join('');
