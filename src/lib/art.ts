// Game art for the sky chart: icon sheets (pre-masked to circles once, so drawing is a plain
// blit) and ascendancy/class backgrounds, loaded lazily. Calls `onReady` whenever new art lands.

import type { TreeData } from "./api";

export interface IconSprite {
  src: CanvasImageSource;
  sx: number;
  sy: number;
  size: number;
}

interface LoadedSheet {
  lit: HTMLCanvasElement;
  dim: HTMLCanvasElement;
  cell: number;
  cols: number;
}

/** `readable`: asked for with CORS, so its pixels can be read (`tint`) even from a synced set's own
 *  tree art, which comes from another origin (gamedata.localhost, which allows any). */
function loadImage(url: string, readable = false): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    if (readable) img.crossOrigin = "anonymous";
    img.decoding = "async";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`failed to load ${url}`));
    img.src = url;
  });
}

/** Art with a frame of its own painted in: Mind Over Matter's sits in a glowing bubble, so inside
 *  the rim it read as a smaller, blurred keystone (#328). Such a cell is drawn zoomed into the part
 *  inside its frame, so the symbol fills the circle as the other keystones do. `s`: the share of
 *  the cell kept; `cx`, `cy`: its center, as shares of the cell. */
const CROP: Record<string, { s: number; cx: number; cy: number }> = {
  "Art/2DArt/SkillIcons/passives/heroicspirit.dds": { s: 0.78, cx: 0.5, cy: 0.56 },
};

/** Copies a sheet to a canvas, zooms the cells in `crops` (cell index to crop), and cuts every
 *  cell to a circle (with a 1px soft edge). */
function maskSheet(img: HTMLImageElement, cell: number, cols: number, crops: Map<number, (typeof CROP)[string]>): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = img.width;
  c.height = img.height;
  const g = c.getContext("2d")!;
  g.drawImage(img, 0, 0);
  for (const [i, k] of crops) {
    const x = (i % cols) * cell, y = Math.floor(i / cols) * cell;
    g.clearRect(x, y, cell, cell);
    g.drawImage(img, x + (k.cx - k.s / 2) * cell, y + (k.cy - k.s / 2) * cell, k.s * cell, k.s * cell, x, y, cell, cell);
  }
  g.globalCompositeOperation = "destination-in";
  const rows = Math.ceil(img.height / cell);
  g.beginPath();
  for (let r = 0; r < rows; r++)
    for (let k = 0; k < cols; k++) {
      const cx = k * cell + cell / 2, cy = r * cell + cell / 2;
      g.moveTo(cx + cell / 2 - 1, cy);
      g.arc(cx, cy, cell / 2 - 1, 0, Math.PI * 2);
    }
  g.fill();
  return c;
}

/** The hue of the sky chart's gold, your allocated passives (#d9b45a). */
const GOLD_HUE = hueSat(0xd9, 0xb4, 0x5a)[0];

/** The hue (degrees) and saturation (0 to 1) of an RGB color. */
function hueSat(r: number, g: number, b: number): [number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  if (d === 0) return [0, 0];
  const l = (max + min) / 2;
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s];
}

export class TreeArt {
  private sheets: (LoadedSheet | null)[] = [];
  private bgs = new Map<string, HTMLImageElement | "loading" | "failed">();
  private conns = new Map<string, HTMLImageElement | "loading" | "failed">();
  private socketSheet: HTMLImageElement | null = null;

  constructor(private tree: TreeData, private onReady: () => void) {
    const art = tree.art;
    if (!art) return;
    if (art.sockets) {
      // A full path: a synced tree converted before the socket art borrows the built-in sheet.
      const file = art.sockets.file;
      loadImage(file.startsWith("/") ? file : `${art.base}/${file}`, true).then(
        (img) => { this.socketSheet = img; this.onReady(); },
        (e) => console.warn("[doryani] socket art unavailable:", e),
      );
    }
    this.sheets = art.sheets.map(() => null);
    art.sheets.forEach(async (s, i) => {
      try {
        const [lit, dim] = await Promise.all([
          // Readable, so a passive's color can be read from its icon (`iconTint`) on a synced set's art too.
          loadImage(`${art.base}/${s.file}`, true),
          loadImage(`${art.base}/${s.dimFile}`, true),
        ]);
        const crops = new Map(Object.entries(CROP).flatMap(([path, k]) => {
          const hit = art.icons[path];
          return hit && hit[0] === i ? [[hit[1], k] as const] : [];
        }));
        this.sheets[i] = { lit: maskSheet(lit, s.cell, s.cols, crops), dim: maskSheet(dim, s.cell, s.cols, crops), cell: s.cell, cols: s.cols };
        this.onReady();
      } catch (e) {
        console.warn("[doryani] icon sheet unavailable:", e);
      }
    });
  }

  /** Each sheet cell drawn so far, cut out to a canvas of its own (#758). The chart draws a
   *  passive's icon and then its frame, from two sheets; drawn straight from the sheets, that
   *  alternation re-uploads the 3200px icon sheet to the GPU at every passive once the browser has
   *  moved the sheet out of GPU memory, which it does partway through a session, and each frame
   *  then takes seconds. A cell's own canvas is small enough to stay cached. */
  private pieces = new WeakMap<CanvasImageSource, Map<number, HTMLCanvasElement>>();

  /** Cell `i` of `src`, a sheet of `cols` columns of `cell`-pixel cells, as a sprite of its own. */
  private piece(src: HTMLCanvasElement | HTMLImageElement, i: number, cols: number, cell: number): IconSprite {
    let cut = this.pieces.get(src);
    if (!cut) this.pieces.set(src, (cut = new Map()));
    let c = cut.get(i);
    if (!c) {
      c = document.createElement("canvas");
      c.width = c.height = cell;
      c.getContext("2d")!.drawImage(src, (i % cols) * cell, Math.floor(i / cols) * cell, cell, cell, 0, 0, cell, cell);
      cut.set(i, c);
    }
    return { src: c, sx: 0, sy: 0, size: cell };
  }

  icon(path: string | undefined, lit: boolean): IconSprite | null {
    if (!path) return null;
    const hit = this.tree.art?.icons[path];
    if (!hit) return null;
    const sheet = this.sheets[hit[0]];
    if (!sheet) return null;
    return this.piece(lit ? sheet.lit : sheet.dim, hit[1], sheet.cols, sheet.cell);
  }

  /** A jewel socket sprite (a frame, or a jewel by base or unique name), drawn as it is; null
   *  until the sheet has loaded, or when this art has none by that name. */
  socket(name: string | undefined): IconSprite | null {
    const s = this.tree.art?.sockets;
    const i = name === undefined ? undefined : s?.cells[name];
    if (!s || i === undefined || !this.socketSheet) return null;
    return this.piece(this.socketSheet, i, s.cols, s.cell);
  }

  private tints = new Map<string, string | null>();

  /** A jewel's own color, from its picture in the socket art (a Sapphire's blue, a Ruby's red),
   *  for a dot too small to hold the picture; null until the sheet has loaded, or when this art
   *  has no picture by that name. The colorful pixels count most, so a dark rim or a gray setting
   *  doesn't wash it out, and it is brought to one lightness, so every jewel reads on the sky. */
  tint(name: string | undefined): string | null {
    if (name === undefined) return null;
    if (this.tints.has(name)) return this.tints.get(name)!;
    return this.tintOf(name, this.socket(name), "jewel");
  }

  /** A passive's own color, from its icon (a fire passive's red, a minion passive's green), for a
   *  star zoomed out too far to show the icon (#553); worked out as a jewel's is. */
  iconTint(path: string | undefined): string | null {
    if (path === undefined) return null;
    const key = `icon:${path}`;
    if (this.tints.has(key)) return this.tints.get(key)!;
    return this.tintOf(key, this.icon(path, true), "passive");
  }

  private tintOf(key: string, sprite: IconSprite | null, what: string): string | null {
    if (!sprite) return null;
    const n = 16;
    const c = document.createElement("canvas");
    c.width = c.height = n;
    const g = c.getContext("2d", { willReadFrequently: true })!;
    g.drawImage(sprite.src, sprite.sx, sprite.sy, sprite.size, sprite.size, 0, 0, n, n);
    let px: Uint8ClampedArray;
    try {
      px = g.getImageData(0, 0, n, n).data;
    } catch (e) {
      // Unreadable art (a sheet from another origin without CORS): the caller falls back to its
      // own color (a jewel's rarity, a passive's ink), and the miss is kept, so the tree's drawing never stops on it.
      console.warn(`[doryani] ${what} color unreadable:`, e);
      this.tints.set(key, null);
      return null;
    }
    let r = 0, gr = 0, b = 0, w = 0;
    for (let i = 0; i < px.length; i += 4) {
      const max = Math.max(px[i], px[i + 1], px[i + 2]), min = Math.min(px[i], px[i + 1], px[i + 2]);
      const weight = (px[i + 3] / 255) * ((max - min) / 255 + 0.02);
      r += px[i] * weight;
      gr += px[i + 1] * weight;
      b += px[i + 2] * weight;
      w += weight;
    }
    let tint: string | null = null;
    if (w > 0) {
      const [h, s] = hueSat(r / w, gr / w, b / w);
      // A colorless jewel stays gray rather than taking the hue of noise.
      const sat = s < 0.08 ? 0 : Math.max(s, 0.5);
      // A hue near the gold of allocation (about 43 degrees: the ring around it, the path to it)
      // would read as more gold, so it is drawn a step darker to stand apart.
      const nearGold = sat > 0 && Math.abs(((h - GOLD_HUE + 540) % 360) - 180) <= 25;
      tint = `hsl(${Math.round(h)} ${Math.round(sat * 100)}% ${nearGold ? 48 : 62}%)`;
    }
    this.tints.set(key, tint);
    return tint;
  }

  /** A connector picture by upstream asset name, once loaded (null until then, or if the art has none). */
  connector(name: string): HTMLImageElement | null {
    const file = this.tree.art?.connectors?.[name];
    if (!file) return null;
    const have = this.conns.get(name);
    if (have instanceof HTMLImageElement) return have;
    if (have) return null;
    this.conns.set(name, "loading");
    loadImage(`${this.tree.art!.base}/${file}`).then(
      (img) => { this.conns.set(name, img); this.onReady(); },
      () => this.conns.set(name, "failed"),
    );
    return null;
  }

  /** Does this tree's art have connector pictures at all? */
  get hasConnectors(): boolean {
    return !!this.tree.art?.connectors && Object.keys(this.tree.art.connectors).length > 0;
  }

  background(image: string | undefined): HTMLImageElement | null {
    const art = this.tree.art;
    if (!image || !art) return null;
    const have = this.bgs.get(image);
    if (have instanceof HTMLImageElement) return have;
    if (have) return null;
    const file = art.backgrounds[image];
    if (!file) {
      this.bgs.set(image, "failed");
      return null;
    }
    this.bgs.set(image, "loading");
    loadImage(`${art.base}/${file}`).then(
      (img) => { this.bgs.set(image, img); this.onReady(); },
      () => this.bgs.set(image, "failed"),
    );
    return null;
  }
}
