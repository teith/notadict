// The sound of films: MPEG-1 Audio Layer II. After pl_mpeg by Dominic Szablewski (MIT licence,
// https://github.com/phoboslab/pl_mpeg), which goes back to kjmp2 by Martin J. Fiedler.
import { Bits } from './film';
import { BANDS, CLASSES, LEVELS, LIMITS, QUANTS, WINDOW } from './film-tables';

const RATES = [44100, 48000, 32000];
/** Thousands of bits in a second. */
const SPEEDS = [32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384];
const FACTORS = [0x02000000, 0x01965fea, 0x01428a30];
/** Samples in a piece. */
export const PIECE = 1152;

interface Head { rate: number; speed: number; mode: number; both: number; length: number; from: number }
function head(b: Uint8Array, i: number): Head | undefined {
  // Layer II only.
  if (b[i] !== 0xff || (b[i + 1] & 0xfe) !== 0xfc) return;
  const speed = (b[i + 2] >> 4) - 1, rate = (b[i + 2] >> 2) & 3, mode = b[i + 3] >> 6;
  if (speed < 0 || speed > 13 || rate > 2) return;
  const length = Math.floor((144000 * SPEEDS[speed]) / RATES[rate]) + ((b[i + 2] >> 1) & 1);
  // From this band on two channels are one.
  const both = mode === 3 ? 0 : mode === 1 ? (((b[i + 3] >> 4) & 3) + 1) * 4 : 32;
  return { rate, speed, mode, both, length, from: i + (b[i + 1] & 1 ? 4 : 6) };
}

const three = () => Array.from({ length: 32 }, () => [0, 0, 0]);

export class Sound {
  /** Samples in a second. */
  readonly rate: number;
  readonly channels: number;
  private readonly pieces: number[] = [];
  private readonly bits: Bits;
  private readonly window = new Float32Array(1024);
  private readonly waves = [new Float32Array(1024), new Float32Array(1024)];
  private readonly sums = new Float32Array(32);
  private readonly bands = new Float64Array(32);
  private readonly factors = [three(), three()];
  private readonly samples = [three(), three()];
  private at = 0;

  constructor(b: Uint8Array) {
    this.bits = new Bits(b);
    this.window.set(WINDOW);
    this.window.set(WINDOW, 512);
    let first: Head | undefined;
    for (let i = 0; i + 4 < b.length; ) {
      const h = head(b, i);
      if (!h || (first && (h.rate !== first.rate || (h.mode === 3) !== (first.mode === 3))) || i + h.length > b.length) {
        i++;
        continue;
      }
      first ??= h;
      this.pieces.push(i);
      i += h.length;
    }
    if (!first) throw new Error('no sound');
    this.rate = RATES[first.rate];
    this.channels = first.mode === 3 ? 1 : 2;
  }
  get count() {
    return this.pieces.length;
  }

  /** Writes the samples of a piece, a list for each channel. */
  read(n: number, out: Float32Array[], to: number) {
    const { bits, samples, factors, channels } = this;
    const h = head(bits.bytes, this.pieces[n])!;
    bits.at = h.from * 8;
    const limit = LIMITS[CLASSES[channels - 1][h.speed]][h.rate], bands = limit & 63, table = BANDS[limit >> 6];
    const both = Math.min(h.both, bands);
    const levels: (number[] | undefined)[][] = [[], []], chosen: number[][] = [[], []];
    for (let s = 0; s < bands; s++) {
      const read = () => LEVELS[QUANTS[table[s] & 15][bits.read(table[s] >> 4)] - 1];
      levels[0][s] = read();
      levels[1][s] = s < both ? read() : levels[0][s];
    }
    for (let s = 0; s < bands; s++) for (let c = 0; c < channels; c++) if (levels[c][s]) chosen[c][s] = bits.read(2);
    for (let s = 0; s < bands; s++) {
      for (let c = 0; c < channels; c++) {
        if (!levels[c][s]) continue;
        // Parts of a piece may share a factor.
        const how = chosen[c][s], f = factors[c][s], one = bits.read(6);
        f[0] = one;
        f[1] = how === 0 || how === 3 ? bits.read(6) : one;
        f[2] = how === 0 || how === 1 ? bits.read(6) : how === 3 ? f[1] : one;
      }
    }
    for (let part = 0; part < 12; part++) {
      for (let s = 0; s < 32; s++) {
        const numbers = [this.three(levels[0][s]), s < both && channels > 1 ? this.three(levels[1][s]) : undefined];
        // What two channels share has a loudness for each.
        for (let c = 0; c < channels; c++) this.scale(numbers[c] ?? numbers[0], levels[c][s], factors[c][s][part >> 2], samples[c][s]);
      }
      for (let k = 0; k < 3; k++, to += 32) {
        this.at = (this.at - 64) & 1023;
        for (let c = 0; c < channels; c++) this.put(c, k, out[c], to);
      }
    }
  }

  /** Three samples as they are written. */
  private three(levels: number[] | undefined) {
    if (!levels) return;
    const [count, grouped, size] = levels, { bits } = this;
    if (!grouped) return [bits.read(size), bits.read(size), bits.read(size)];
    const all = bits.read(size);
    return [all % count, Math.floor(all / count) % count, Math.floor(all / count / count)];
  }
  private scale(numbers: number[] | undefined, levels: number[] | undefined, factor: number, out: number[]) {
    if (!numbers || !levels) return void out.fill(0);
    const count = levels[0], shift = Math.floor(factor / 3);
    const f = factor === 63 ? 0 : (FACTORS[factor % 3] + ((1 << shift) >> 1)) >> shift;
    const by = Math.floor(65536 / (count + 1)), middle = ((count + 1) >> 1) - 1;
    for (let k = 0; k < 3; k++) {
      const v = (middle - numbers[k]) * by;
      out[k] = (v * (f >> 12) + ((v * (f & 4095) + 2048) >> 12)) >> 12;
    }
  }

  private put(channel: number, k: number, out: Float32Array, to: number) {
    const { bands, sums, window, at } = this, waves = this.waves[channel], samples = this.samples[channel];
    for (let i = 0; i < 32; i++) bands[i] = samples[i][k];
    transform(bands, waves, at);
    sums.fill(0);
    let w = 512 - (at >> 1), v = (at % 128) >> 1;
    const add = () => {
      for (; v < 1024; v += 96, w += 32) for (let i = 0; i < 32; i++) sums[i] += window[w++] * waves[v++];
    };
    add();
    w -= 480;
    v = 1120 - v;
    add();
    for (let i = 0; i < 32; i++) out[to + i] = sums[i] / -1090519040;
  }
}

/** Bands become waves. */
function transform(s: Float64Array, d: Float32Array, dp: number) {
  let t01, t02, t03, t04, t05, t06, t07, t08, t09, t10, t11, t12, t13, t14, t15, t16, t17,
    t18, t19, t20, t21, t22, t23, t24, t25, t26, t27, t28, t29, t30, t31, t32, t33;
  
  t01 = s[0] + s[31]; t02 = (s[0] - s[31]) * 0.500602998235;
  t03 = s[1] + s[30]; t04 = (s[1] - s[30]) * 0.505470959898;
  t05 = s[2] + s[29]; t06 = (s[2] - s[29]) * 0.515447309923;
  t07 = s[3] + s[28]; t08 = (s[3] - s[28]) * 0.53104259109;
  t09 = s[4] + s[27]; t10 = (s[4] - s[27]) * 0.553103896034;
  t11 = s[5] + s[26]; t12 = (s[5] - s[26]) * 0.582934968206;
  t13 = s[6] + s[25]; t14 = (s[6] - s[25]) * 0.622504123036;
  t15 = s[7] + s[24]; t16 = (s[7] - s[24]) * 0.674808341455;
  t17 = s[8] + s[23]; t18 = (s[8] - s[23]) * 0.744536271002;
  t19 = s[9] + s[22]; t20 = (s[9] - s[22]) * 0.839349645416;
  t21 = s[10] + s[21]; t22 = (s[10] - s[21]) * 0.972568237862;
  t23 = s[11] + s[20]; t24 = (s[11] - s[20]) * 1.16943993343;
  t25 = s[12] + s[19]; t26 = (s[12] - s[19]) * 1.48416461631;
  t27 = s[13] + s[18]; t28 = (s[13] - s[18]) * 2.05778100995;
  t29 = s[14] + s[17]; t30 = (s[14] - s[17]) * 3.40760841847;
  t31 = s[15] + s[16]; t32 = (s[15] - s[16]) * 10.1900081235;
  t33 = t01 + t31; t31 = (t01 - t31) * 0.502419286188;
  t01 = t03 + t29; t29 = (t03 - t29) * 0.52249861494;
  t03 = t05 + t27; t27 = (t05 - t27) * 0.566944034816;
  t05 = t07 + t25; t25 = (t07 - t25) * 0.64682178336;
  t07 = t09 + t23; t23 = (t09 - t23) * 0.788154623451;
  t09 = t11 + t21; t21 = (t11 - t21) * 1.06067768599;
  t11 = t13 + t19; t19 = (t13 - t19) * 1.72244709824;
  t13 = t15 + t17; t17 = (t15 - t17) * 5.10114861869;
  t15 = t33 + t13; t13 = (t33 - t13) * 0.509795579104;
  t33 = t01 + t11; t01 = (t01 - t11) * 0.601344886935;
  t11 = t03 + t09; t09 = (t03 - t09) * 0.899976223136;
  t03 = t05 + t07; t07 = (t05 - t07) * 2.56291544774;
  t05 = t15 + t03; t15 = (t15 - t03) * 0.541196100146;
  t03 = t33 + t11; t11 = (t33 - t11) * 1.30656296488;
  t33 = t05 + t03; t05 = (t05 - t03) * 0.707106781187;
  t03 = t15 + t11; t15 = (t15 - t11) * 0.707106781187;
  t03 += t15;
  t11 = t13 + t07; t13 = (t13 - t07) * 0.541196100146;
  t07 = t01 + t09; t09 = (t01 - t09) * 1.30656296488;
  t01 = t11 + t07; t07 = (t11 - t07) * 0.707106781187;
  t11 = t13 + t09; t13 = (t13 - t09) * 0.707106781187;
  t11 += t13; t01 += t11;
  t11 += t07; t07 += t13;
  t09 = t31 + t17; t31 = (t31 - t17) * 0.509795579104;
  t17 = t29 + t19; t29 = (t29 - t19) * 0.601344886935;
  t19 = t27 + t21; t21 = (t27 - t21) * 0.899976223136;
  t27 = t25 + t23; t23 = (t25 - t23) * 2.56291544774;
  t25 = t09 + t27; t09 = (t09 - t27) * 0.541196100146;
  t27 = t17 + t19; t19 = (t17 - t19) * 1.30656296488;
  t17 = t25 + t27; t27 = (t25 - t27) * 0.707106781187;
  t25 = t09 + t19; t19 = (t09 - t19) * 0.707106781187;
  t25 += t19;
  t09 = t31 + t23; t31 = (t31 - t23) * 0.541196100146;
  t23 = t29 + t21; t21 = (t29 - t21) * 1.30656296488;
  t29 = t09 + t23; t23 = (t09 - t23) * 0.707106781187;
  t09 = t31 + t21; t31 = (t31 - t21) * 0.707106781187;
  t09 += t31; t29 += t09; t09 += t23; t23 += t31;
  t17 += t29; t29 += t25; t25 += t09; t09 += t27;
  t27 += t23; t23 += t19; t19 += t31;
  t21 = t02 + t32; t02 = (t02 - t32) * 0.502419286188;
  t32 = t04 + t30; t04 = (t04 - t30) * 0.52249861494;
  t30 = t06 + t28; t28 = (t06 - t28) * 0.566944034816;
  t06 = t08 + t26; t08 = (t08 - t26) * 0.64682178336;
  t26 = t10 + t24; t10 = (t10 - t24) * 0.788154623451;
  t24 = t12 + t22; t22 = (t12 - t22) * 1.06067768599;
  t12 = t14 + t20; t20 = (t14 - t20) * 1.72244709824;
  t14 = t16 + t18; t16 = (t16 - t18) * 5.10114861869;
  t18 = t21 + t14; t14 = (t21 - t14) * 0.509795579104;
  t21 = t32 + t12; t32 = (t32 - t12) * 0.601344886935;
  t12 = t30 + t24; t24 = (t30 - t24) * 0.899976223136;
  t30 = t06 + t26; t26 = (t06 - t26) * 2.56291544774;
  t06 = t18 + t30; t18 = (t18 - t30) * 0.541196100146;
  t30 = t21 + t12; t12 = (t21 - t12) * 1.30656296488;
  t21 = t06 + t30; t30 = (t06 - t30) * 0.707106781187;
  t06 = t18 + t12; t12 = (t18 - t12) * 0.707106781187;
  t06 += t12;
  t18 = t14 + t26; t26 = (t14 - t26) * 0.541196100146;
  t14 = t32 + t24; t24 = (t32 - t24) * 1.30656296488;
  t32 = t18 + t14; t14 = (t18 - t14) * 0.707106781187;
  t18 = t26 + t24; t24 = (t26 - t24) * 0.707106781187;
  t18 += t24; t32 += t18;
  t18 += t14; t26 = t14 + t24;
  t14 = t02 + t16; t02 = (t02 - t16) * 0.509795579104;
  t16 = t04 + t20; t04 = (t04 - t20) * 0.601344886935;
  t20 = t28 + t22; t22 = (t28 - t22) * 0.899976223136;
  t28 = t08 + t10; t10 = (t08 - t10) * 2.56291544774;
  t08 = t14 + t28; t14 = (t14 - t28) * 0.541196100146;
  t28 = t16 + t20; t20 = (t16 - t20) * 1.30656296488;
  t16 = t08 + t28; t28 = (t08 - t28) * 0.707106781187;
  t08 = t14 + t20; t20 = (t14 - t20) * 0.707106781187;
  t08 += t20;
  t14 = t02 + t10; t02 = (t02 - t10) * 0.541196100146;
  t10 = t04 + t22; t22 = (t04 - t22) * 1.30656296488;
  t04 = t14 + t10; t10 = (t14 - t10) * 0.707106781187;
  t14 = t02 + t22; t02 = (t02 - t22) * 0.707106781187;
  t14 += t02; t04 += t14; t14 += t10; t10 += t02;
  t16 += t04; t04 += t08; t08 += t14; t14 += t28;
  t28 += t10; t10 += t20; t20 += t02; t21 += t16;
  t16 += t32; t32 += t04; t04 += t06; t06 += t08;
  t08 += t18; t18 += t14; t14 += t30; t30 += t28;
  t28 += t26; t26 += t10; t10 += t12; t12 += t20;
  t20 += t24; t24 += t02;
  d[dp + 48] = -t33;
  d[dp + 49] = d[dp + 47] = -t21;
  d[dp + 50] = d[dp + 46] = -t17;
  d[dp + 51] = d[dp + 45] = -t16;
  d[dp + 52] = d[dp + 44] = -t01;
  d[dp + 53] = d[dp + 43] = -t32;
  d[dp + 54] = d[dp + 42] = -t29;
  d[dp + 55] = d[dp + 41] = -t04;
  d[dp + 56] = d[dp + 40] = -t03;
  d[dp + 57] = d[dp + 39] = -t06;
  d[dp + 58] = d[dp + 38] = -t25;
  d[dp + 59] = d[dp + 37] = -t08;
  d[dp + 60] = d[dp + 36] = -t11;
  d[dp + 61] = d[dp + 35] = -t18;
  d[dp + 62] = d[dp + 34] = -t09;
  d[dp + 63] = d[dp + 33] = -t14;
  d[dp + 32] = -t05;
  d[dp + 0] = t05; d[dp + 31] = -t30;
  d[dp + 1] = t30; d[dp + 30] = -t27;
  d[dp + 2] = t27; d[dp + 29] = -t28;
  d[dp + 3] = t28; d[dp + 28] = -t07;
  d[dp + 4] = t07; d[dp + 27] = -t26;
  d[dp + 5] = t26; d[dp + 26] = -t23;
  d[dp + 6] = t23; d[dp + 25] = -t10;
  d[dp + 7] = t10; d[dp + 24] = -t15;
  d[dp + 8] = t15; d[dp + 23] = -t12;
  d[dp + 9] = t12; d[dp + 22] = -t19;
  d[dp + 10] = t19; d[dp + 21] = -t20;
  d[dp + 11] = t20; d[dp + 20] = -t13;
  d[dp + 12] = t13; d[dp + 19] = -t24;
  d[dp + 13] = t24; d[dp + 18] = -t31;
  d[dp + 14] = t31; d[dp + 17] = -t02;
  d[dp + 15] = t02; d[dp + 16] = 0;
}
