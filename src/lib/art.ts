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

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.decoding = "async";
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`failed to load ${url}`));
    img.src = url;
  });
}

/** Copies a sheet to a canvas and cuts every cell to a circle (with a 1px soft edge). */
function maskSheet(img: HTMLImageElement, cell: number, cols: number): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = img.width;
  c.height = img.height;
  const g = c.getContext("2d")!;
  g.drawImage(img, 0, 0);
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

export class TreeArt {
  private sheets: (LoadedSheet | null)[] = [];
  private bgs = new Map<string, HTMLImageElement | "loading" | "failed">();

  constructor(private tree: TreeData, private onReady: () => void) {
    const art = tree.art;
    if (!art) return;
    this.sheets = art.sheets.map(() => null);
    art.sheets.forEach(async (s, i) => {
      try {
        const [lit, dim] = await Promise.all([
          loadImage(`${art.base}/${s.file}`),
          loadImage(`${art.base}/${s.dimFile}`),
        ]);
        this.sheets[i] = { lit: maskSheet(lit, s.cell, s.cols), dim: maskSheet(dim, s.cell, s.cols), cell: s.cell, cols: s.cols };
        this.onReady();
      } catch (e) {
        console.warn("[doryani] icon sheet unavailable:", e);
      }
    });
  }

  icon(path: string | undefined, lit: boolean): IconSprite | null {
    if (!path) return null;
    const hit = this.tree.art?.icons[path];
    if (!hit) return null;
    const sheet = this.sheets[hit[0]];
    if (!sheet) return null;
    const i = hit[1];
    return {
      src: lit ? sheet.lit : sheet.dim,
      sx: (i % sheet.cols) * sheet.cell,
      sy: Math.floor(i / sheet.cols) * sheet.cell,
      size: sheet.cell,
    };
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
