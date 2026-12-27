// Films on discs of electronic books are in MPEG-1, which no WebView plays. This module reads the pictures,
// film-sound.ts the sound. After pl_mpeg by Dominic Szablewski (MIT licence, https://github.com/phoboslab/pl_mpeg).
import { ASPECTS, COEFFICIENT, INTRA, KIND_B, KIND_I, KIND_P, MOTION, PATTERN, PREMULTIPLIER, RATES, SIZE_CHROMA, SIZE_LUMA, STEP, ZIG_ZAG } from './film-tables';

/** Reads bit by bit. After the end there are zeros. */
export class Bits {
  /** In bits. */
  at = 0;
  constructor(readonly bytes: Uint8Array) {}
  read(count: number) {
    let value = 0;
    while (count > 0) {
      const rest = 8 - (this.at & 7), n = Math.min(rest, count);
      value = (value << n) | (((this.bytes[this.at >> 3] || 0) >> (rest - n)) & (0xff >> (8 - n)));
      this.at += n;
      count -= n;
    }
    return value;
  }
  /** A code of variable length, see film-tables.ts. Zero for one that does not exist. */
  code(tree: Int16Array | Uint16Array) {
    let place = 0;
    while (true) {
      place += ((this.bytes[this.at >> 3] || 0) >> (7 - (this.at & 7))) & 1;
      this.at++;
      const next = tree[place * 2];
      if (next <= 0 || next > 999) return tree[place * 2 + 1];
      place = next;
    }
  }
}

/** Takes apart what is mixed in a file. `lead` tells how many seconds after the pictures the sound begins. */
export function split(b: Uint8Array) {
  const pictures: Uint8Array[] = [], sound: Uint8Array[] = [];
  const begins: (number | undefined)[] = [];
  let mixed = false;
  for (let i = 0; i + 6 < b.length; ) {
    if (b[i] || b[i + 1] || b[i + 2] !== 1 || b[i + 3] < 0xba) {
      i++;
      continue;
    }
    const kind = b[i + 3];
    mixed ||= kind === 0xba;
    if (!mixed) break;
    if (kind === 0xba) {
      i += 4;
      continue;
    }
    const end = i + 6 + b[i + 4] * 256 + b[i + 5];
    // The first film and the first sound.
    const which = kind === 0xe0 ? 0 : kind === 0xc0 ? 1 : -1;
    if (which >= 0) {
      let p = i + 6;
      while (b[p] === 0xff) p++;
      if (b[p] >> 6 === 1) p += 2;
      const times = b[p] >> 4;
      if (times === 2 || times === 3) {
        begins[which] ??= (((b[p] >> 1) & 7) * 2 ** 30 + (((b[p + 1] << 7) | (b[p + 2] >> 1)) << 15) + ((b[p + 3] << 7) | (b[p + 4] >> 1))) / 90000;
        p += times === 3 ? 10 : 5;
      } else p++;
      if (p < end) (which ? sound : pictures).push(b.subarray(p, end));
    }
    i = end;
  }
  return mixed ? { pictures: join(pictures), sound: join(sound), lead: (begins[1] ?? 0) - (begins[0] ?? 0) } : { pictures: b, sound: new Uint8Array(0), lead: 0 };
}
function join(parts: Uint8Array[]) {
  const all = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    all.set(p, at);
    at += p.length;
  }
  return all;
}

/** Light and two colours, each a byte. A colour stands for four points. */
type Planes = [Uint8Array, Uint8Array, Uint8Array];
interface Picture {
  /** In bytes. */
  at: number;
  /** 1 stands by itself, 2 is made from one before it, 3 from two on both sides. */
  kind: number;
  /** Its place among those that are shown, which is not the one in the file. */
  shown: number;
}
interface Motion { whole: number; bits: number; on: number; h: number; v: number }

const clamp = (n: number) => (n > 255 ? 255 : n < 0 ? 0 : n);

export class Pictures {
  readonly width: number;
  readonly height: number;
  /** How wide a point is for its height. */
  readonly aspect: number;
  /** Pictures in a second. */
  readonly rate: number;
  readonly count: number;
  /** The place of the first one that can be shown. */
  readonly first: number;
  private readonly bits: Bits;
  private readonly list: Picture[] = [];
  private readonly across: number;
  private readonly down: number;
  private readonly intra = INTRA.slice();
  private readonly inter = new Uint8Array(64).fill(16);
  private readonly block = new Int32Array(64);
  private readonly dc = [128, 128, 128];
  private readonly forward: Motion = { whole: 0, bits: 0, on: 0, h: 0, v: 0 };
  private readonly backward: Motion = { whole: 0, bits: 0, on: 0, h: 0, v: 0 };
  /** The one being made, and those before and after it. */
  private now: Planes;
  private before: Planes;
  private after: Planes;
  private next = 0;
  /** Made, but others come before it. */
  private waiting: Picture | undefined;
  private paired = false;
  private kind = 0;
  private quant = 0;
  private place = 0;
  private row = 0;
  private column = 0;
  private alone = false;

  constructor(b: Uint8Array) {
    this.bits = new Bits(b);
    let head = -1, group = 0, last = -1;
    for (let i = 0; i + 6 < b.length; i++) {
      if (b[i + 2] > 1) i += 2;
      else if (!b[i] && !b[i + 1] && b[i + 2] === 1) {
        const what = b[i + 3];
        if (what === 0xb3 && head < 0) head = i + 4;
        if (what === 0xb8) group = last + 1;
        if (what === 0 && head >= 0) {
          const kind = (b[i + 5] >> 3) & 7, shown = group + ((b[i + 4] << 2) | (b[i + 5] >> 6));
          if (kind >= 1 && kind <= 3) this.list.push({ at: i + 4, kind, shown });
          last = Math.max(last, shown);
        }
        i += 3;
      }
    }
    this.bits.at = head * 8;
    this.width = this.bits.read(12);
    this.height = this.bits.read(12);
    if (head < 0 || !this.width || !this.height || !this.list.length) throw new Error('not a film in MPEG-1');
    this.aspect = 1 / (ASPECTS[Math.max(0, this.bits.read(4) - 1)] || 1);
    this.rate = RATES[this.bits.read(4)] || 25;
    this.bits.read(30);
    for (const matrix of [this.intra, this.inter]) if (this.bits.read(1)) for (const n of ZIG_ZAG) matrix[n] = this.bits.read(8);
    this.count = last + 1;
    this.first = this.list.find((p) => p.kind === 1)?.shown ?? 0;
    this.across = (this.width + 15) >> 4;
    this.down = (this.height + 15) >> 4;
    const size = this.across * this.down * 64;
    const planes = (): Planes => [new Uint8Array(size * 4), new Uint8Array(size).fill(128), new Uint8Array(size).fill(128)];
    [this.now, this.before, this.after] = [planes(), planes(), planes()];
    this.seek(0);
  }

  /** Goes to the last picture before a place that stands by itself. */
  seek(shown: number) {
    let to = this.list.findIndex((p) => p.kind === 1);
    this.list.forEach((p, i) => p.kind === 1 && p.shown <= shown && (to = i));
    this.next = Math.max(0, to);
    this.waiting = undefined;
    this.paired = false;
  }

  /** The next one that is shown, good until the one after it is read. Who is late leaves out what others are not made from. */
  read(late = false): { planes: Planes; shown: number } | undefined {
    while (this.next < this.list.length) {
      const p = this.list[this.next++];
      if (p.kind === 3) {
        // What it is made from may lie before the place where the reading began.
        if (late || !this.paired) continue;
        this.picture(p);
        return { planes: this.now, shown: p.shown };
      }
      this.picture(p);
      [this.before, this.after, this.now] = [this.after, this.now, this.before];
      const ready = this.waiting;
      this.waiting = p;
      if (ready) {
        this.paired = true;
        return { planes: this.before, shown: ready.shown };
      }
    }
    const last = this.waiting;
    this.waiting = undefined;
    return last && { planes: this.after, shown: last.shown };
  }

  private picture({ at, kind }: Picture) {
    const bits = this.bits, b = bits.bytes;
    bits.at = at * 8 + 29;
    this.kind = kind;
    for (const m of kind === 1 ? [] : kind === 2 ? [this.forward] : [this.forward, this.backward]) {
      m.whole = bits.read(1);
      m.bits = Math.max(0, bits.read(3) - 1);
    }
    for (let i = (bits.at + 7) >> 3; i + 3 < b.length; i++) {
      if (b[i] || b[i + 1] || b[i + 2] !== 1) continue;
      const what = b[i + 3];
      // Remarks may come before the first strip.
      if (what === 0xb5 || what === 0xb2) continue;
      if (what < 1 || what > 0xaf) return;
      bits.at = (i + 4) * 8;
      this.strip(what);
      if (this.place >= this.across * this.down - 1) return;
      i = ((bits.at + 7) >> 3) - 1;
    }
  }

  private reset() {
    this.dc[0] = this.dc[1] = this.dc[2] = 128;
  }
  private still() {
    this.forward.h = this.forward.v = this.backward.h = this.backward.v = 0;
  }

  private strip(number: number) {
    const bits = this.bits;
    this.place = (number - 1) * this.across - 1;
    this.still();
    this.reset();
    this.quant = bits.read(5);
    while (bits.read(1)) bits.at += 8;
    let first = true;
    do {
      this.square(first);
      first = false;
      const at = bits.at, more = bits.read(23);
      bits.at = at;
      if (!more) return;
    } while (this.place < this.across * this.down - 1);
  }

  /** 16 by 16 points. */
  private square(first: boolean) {
    const bits = this.bits;
    let step = 0, n = bits.code(STEP);
    while (n === 34) n = bits.code(STEP);
    while (n === 35) {
      step += 33;
      n = bits.code(STEP);
    }
    step += n;
    if (first) this.place += step;
    else {
      if (this.place + step >= this.across * this.down) {
        this.place = this.across * this.down;
        return;
      }
      if (step > 1) {
        this.reset();
        if (this.kind === 2) this.forward.h = this.forward.v = 0;
      }
      for (; step > 1; step--) {
        this.go(this.place + 1);
        this.predict();
      }
      this.place++;
    }
    this.go(this.place);
    if (this.row >= this.down) return;

    const kind = bits.code(this.kind === 1 ? KIND_I : this.kind === 2 ? KIND_P : KIND_B);
    this.alone = !!(kind & 1);
    this.forward.on = kind & 8;
    this.backward.on = kind & 4;
    if (kind & 16) this.quant = bits.read(5);
    if (this.alone) this.still();
    else {
      this.reset();
      if (this.forward.on) this.move(this.forward);
      else if (this.kind === 2) this.forward.h = this.forward.v = 0;
      if (this.backward.on) this.move(this.backward);
      this.predict();
    }
    const pattern = kind & 2 ? bits.code(PATTERN) : this.alone ? 0x3f : 0;
    for (let i = 0; i < 6; i++) if (pattern & (0x20 >> i)) this.part(i);
  }
  private go(place: number) {
    this.place = place;
    this.row = (place / this.across) | 0;
    this.column = place % this.across;
  }

  private move(m: Motion) {
    m.h = this.moved(m.bits, m.h);
    m.v = this.moved(m.bits, m.v);
  }
  private moved(size: number, from: number) {
    let by = this.bits.code(MOTION);
    if (by && size) {
      const far = ((Math.abs(by) - 1) << size) + this.bits.read(size) + 1;
      by = by < 0 ? -far : far;
    }
    const to = from + by, most = 16 << size;
    return to > most - 1 ? to - most * 2 : to < -most ? to + most * 2 : to;
  }

  private predict() {
    const { forward: f, backward: b } = this;
    // The last one of those that others are made from is here still `after`.
    if (this.kind === 2) return this.copy(this.after, f, false);
    if (f.on) this.copy(this.before, f, false);
    if (b.on || !f.on) this.copy(this.after, b, !!f.on);
  }
  private copy(from: Planes, { h, v, whole }: Motion, mix: boolean) {
    if (whole) [h, v] = [h * 2, v * 2];
    this.shift(from[0], this.now[0], h, v, 16, mix);
    // Towards zero.
    [h, v] = [(h / 2) | 0, (v / 2) | 0];
    this.shift(from[1], this.now[1], h, v, 8, mix);
    this.shift(from[2], this.now[2], h, v, 8, mix);
  }
  /** Copies a square from another place, which may lie between points. */
  private shift(s: Uint8Array, d: Uint8Array, h: number, v: number, size: number, mix: boolean) {
    const line = this.across * size;
    let from = (this.row * size + (v >> 1)) * line + this.column * size + (h >> 1);
    let to = (this.row * line + this.column) * size;
    const last = line * (this.down * size - size + 1) - size;
    if (from < 0 || from > last || to > last) return;
    const right = h & 1, below = v & 1 ? line : 0, rest = line - size;
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++, from++, to++) {
        const p = right && below ? (s[from] + s[from + 1] + s[from + below] + s[from + below + 1] + 2) >> 2
          : right || below ? (s[from] + s[from + right + below] + 1) >> 1 : s[from];
        d[to] = mix ? (d[to] + p + 1) >> 1 : p;
      }
      from += rest;
      to += rest;
    }
  }

  /** 8 by 8 points of the light or of a colour. */
  private part(i: number) {
    const { bits, block } = this;
    const matrix = this.alone ? this.intra : this.inter;
    let n = 0;
    if (this.alone) {
      const plane = i > 3 ? i - 3 : 0, size = bits.code(plane ? SIZE_CHROMA : SIZE_LUMA);
      if (size) {
        const by = bits.read(size);
        this.dc[plane] += by & (1 << (size - 1)) ? by : by + 1 - (1 << size);
      }
      block[0] = this.dc[plane] << 8;
      n = 1;
    }
    while (true) {
      const code = bits.code(COEFFICIENT);
      if (code === 1 && n && !bits.read(1)) break;
      let run = code >> 8, level = code & 255;
      if (code === 0xffff) {
        run = bits.read(6);
        level = bits.read(8);
        if (!level) level = bits.read(8);
        else if (level === 128) level = bits.read(8) - 256;
        else if (level > 128) level -= 256;
      } else if (bits.read(1)) level = -level;
      n += run;
      if (n > 63) {
        block.fill(0);
        return;
      }
      const place = ZIG_ZAG[n++];
      level *= 2;
      if (!this.alone) level += level < 0 ? -1 : 1;
      level = (level * this.quant * matrix[place]) >> 4;
      if (!(level & 1)) level -= level > 0 ? 1 : -1;
      block[place] = Math.max(-2048, Math.min(2047, level)) * PREMULTIPLIER[place];
    }

    const light = i < 4, d = this.now[light ? 0 : i - 3], line = this.across * (light ? 16 : 8);
    let to = light ? (this.row * line + this.column) * 16 + (i & 1) * 8 + (i >> 1) * line * 8 : (this.row * line + this.column) * 8;
    if (n === 1) block.fill((block[0] + 128) >> 8);
    else turn(block);
    for (let y = 0, from = 0; y < 8; y++, to += line - 8) {
      for (let x = 0; x < 8; x++, to++, from++) d[to] = clamp(this.alone ? block[from] : d[to] + block[from]);
    }
    block.fill(0);
  }

  /** Fills an image of the size of the film. */
  paint([light, blue, red]: Planes, out: Uint8ClampedArray) {
    const { width, height } = this, line = this.across * 16;
    for (let y = 0, to = 0; y < height; y++) {
      let at = y * line, colour = (y >> 1) * (line >> 1);
      for (let x = 0; x < width; x++, at++, to += 4) {
        const l = (light[at] - 16) * 1.164, r = red[colour] - 128, b = blue[colour] - 128;
        out[to] = l + 1.596 * r;
        out[to + 1] = l - 0.392 * b - 0.813 * r;
        out[to + 2] = l + 2.017 * b;
        out[to + 3] = 255;
        if (x & 1) colour++;
      }
    }
  }
}

/** Waves become points: the inverse cosine transform, first down, then across. */
function turn(b: Int32Array) {
  for (let pass = 0; pass < 2; pass++) {
    const s = pass ? 1 : 8, half = pass ? 128 : 0, by = pass ? 8 : 0;
    for (let i = 0, o = 0; i < 8; i++, o += pass ? 8 : 1) {
      const b1 = b[o + 4 * s], b3 = b[o + 2 * s] + b[o + 6 * s], b4 = b[o + 5 * s] - b[o + 3 * s];
      const t1 = b[o + s] + b[o + 7 * s], t2 = b[o + 3 * s] + b[o + 5 * s], b6 = b[o + s] - b[o + 7 * s], b7 = t1 + t2, m0 = b[o];
      const x4 = ((b6 * 473 - b4 * 196 + 128) >> 8) - b7, x0 = x4 - (((t1 - t2) * 362 + 128) >> 8);
      const x1 = m0 - b1, x2 = (((b[o + 2 * s] - b[o + 6 * s]) * 362 + 128) >> 8) - b3, x3 = m0 + b1;
      const y3 = x1 + x2, y4 = x3 + b3, y5 = x1 - x2, y6 = x3 - b3, y7 = -x0 - ((b4 * 473 + b6 * 196 + 128) >> 8);
      b[o] = (b7 + y4 + half) >> by;
      b[o + s] = (x4 + y3 + half) >> by;
      b[o + 2 * s] = (y5 - x0 + half) >> by;
      b[o + 3 * s] = (y6 - y7 + half) >> by;
      b[o + 4 * s] = (y6 + y7 + half) >> by;
      b[o + 5 * s] = (x0 + y5 + half) >> by;
      b[o + 6 * s] = (y3 - x4 + half) >> by;
      b[o + 7 * s] = (y4 - b7 + half) >> by;
    }
  }
}
