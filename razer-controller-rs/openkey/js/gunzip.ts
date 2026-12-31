// QuickJS non ha Blob né DecompressionStream, che il driver hmk usa per
// scompattare i metadati della tastiera: qui la parte minima che gli serve.

const LENGTH_BASE = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LENGTH_EXTRA = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
const LIMIT = 4 * 1024 * 1024;

interface Huffman {
  count: number[];
  symbol: number[];
}

function huffman(lengths: number[]): Huffman {
  const count = new Array<number>(16).fill(0);
  for (const l of lengths) count[l]!++;
  count[0] = 0;
  const offset = new Array<number>(16).fill(0);
  for (let i = 1; i < 16; i++) offset[i] = offset[i - 1]! + count[i - 1]!;
  const symbol: number[] = [];
  lengths.forEach((l, s) => {
    if (l) symbol[offset[l]!++] = s;
  });
  return { count, symbol };
}

export function inflateGzip(data: Uint8Array): Uint8Array {
  if (data[0] !== 0x1f || data[1] !== 0x8b || data[2] !== 8) throw new Error("Dati gzip non validi.");
  const flags = data[3]!;
  let pos = 10;
  if (flags & 4) pos += 2 + data[pos]! + (data[pos + 1]! << 8);
  if (flags & 8) while (data[pos++]);
  if (flags & 16) while (data[pos++]);
  if (flags & 2) pos += 2;

  let bits = 0;
  let held = 0;
  const take = (n: number): number => {
    while (held < n) {
      if (pos >= data.length) throw new Error("Dati gzip troncati.");
      bits |= data[pos++]! << held;
      held += 8;
    }
    const v = bits & ((1 << n) - 1);
    bits >>>= n;
    held -= n;
    return v;
  };
  const decode = (h: Huffman): number => {
    let code = 0;
    let first = 0;
    let index = 0;
    for (let len = 1; len < 16; len++) {
      code |= take(1);
      const count = h.count[len]!;
      if (code - first < count) return h.symbol[index + code - first]!;
      index += count;
      first = (first + count) << 1;
      code <<= 1;
    }
    throw new Error("Dati gzip corrotti.");
  };

  const out: number[] = [];
  const emit = (b: number) => {
    if (out.length >= LIMIT) throw new Error("Dati gzip troppo grandi.");
    out.push(b);
  };
  let last = 0;
  do {
    last = take(1);
    const type = take(2);
    if (type === 0) {
      bits = 0;
      held = 0;
      const n = data[pos]! | (data[pos + 1]! << 8);
      pos += 4;
      if (pos + n > data.length) throw new Error("Dati gzip troncati.");
      for (let i = 0; i < n; i++) emit(data[pos++]!);
      continue;
    }
    if (type === 3) throw new Error("Dati gzip corrotti.");
    let literals: Huffman;
    let distances: Huffman;
    if (type === 1) {
      literals = huffman(Array.from({ length: 288 }, (_, i) => (i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8)));
      distances = huffman(new Array<number>(30).fill(5));
    } else {
      const nl = take(5) + 257;
      const nd = take(5) + 1;
      const nc = take(4) + 4;
      const codeLengths = new Array<number>(19).fill(0);
      for (let i = 0; i < nc; i++) codeLengths[ORDER[i]!] = take(3);
      const codes = huffman(codeLengths);
      const lengths: number[] = [];
      while (lengths.length < nl + nd) {
        const s = decode(codes);
        if (s < 16) lengths.push(s);
        else {
          const value = s === 16 ? lengths[lengths.length - 1]! : 0;
          let n = s === 16 ? 3 + take(2) : s === 17 ? 3 + take(3) : 11 + take(7);
          while (n--) lengths.push(value);
        }
      }
      literals = huffman(lengths.slice(0, nl));
      distances = huffman(lengths.slice(nl));
    }
    for (;;) {
      const s = decode(literals);
      if (s === 256) break;
      if (s < 256) {
        emit(s);
        continue;
      }
      const length = LENGTH_BASE[s - 257]! + take(LENGTH_EXTRA[s - 257]!);
      const d = decode(distances);
      const distance = DIST_BASE[d]! + take(DIST_EXTRA[d]!);
      if (distance > out.length) throw new Error("Dati gzip corrotti.");
      for (let i = 0; i < length; i++) emit(out[out.length - distance]!);
    }
  } while (!last);
  return Uint8Array.from(out);
}

/** Installa Blob/DecompressionStream/Response minimi solo dove mancano. */
export function installGunzip(g: any): void {
  if (typeof g.DecompressionStream === "function" && typeof g.Blob === "function" && typeof g.Response === "function")
    return;
  g.Blob = class {
    constructor(private readonly parts: Uint8Array[]) {}
    stream() {
      const data = this.parts[0]!;
      return { pipeThrough: (t: { run(d: Uint8Array): Uint8Array }) => ({ unpack: () => t.run(data) }) };
    }
  };
  g.DecompressionStream = class {
    run(data: Uint8Array) {
      return inflateGzip(data);
    }
  };
  g.Response = class {
    constructor(private readonly body: { unpack(): Uint8Array }) {}
    async arrayBuffer() {
      return this.body.unpack().buffer;
    }
  };
}

installGunzip(globalThis);
