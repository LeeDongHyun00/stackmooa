// 로고의 SVG(docs/stage1/design/logo/), 시안이 쓰는 design/logo.js, 앱이 쓰는 src/design/logo-paths.ts를 만든다.
//   node build-logo.ts

import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { oval, ring, word } from "./lib/letters.ts";
import type { Drawing, WordCut } from "./lib/letters.ts";
import { STAGE1 } from "./lib/load.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const OUT = join(STAGE1, "design/logo");
const APP = join(HERE, "../../src/design/logo-paths.ts");
/** 트레이의 상태 표시(세모, 팔각형, 동그라미)는 먼저 그린 트레이 그림의 것을 쓰고 심볼만 바꾼다. */
const TRAY_BADGES = join(STAGE1, "design/studio/logo/tray");
const TILE = "#0B5D5B";
const ON_TILE = "#F4F8F7";

/** 폭 200px 이상 */
const LARGE: WordCut = {
  track: 3, afterM: 13, gap: 11,
  first: { rx: 52, ry: 53, cy: 89, tilt: 0, side: 27, flat: 21.5 },
  second: { rx: 54, ry: 49.5, cy: 48.5, tilt: -15, side: 27.5, flat: 21.5 },
};
/** 그보다 작을 때. 자간, 틈, 구멍이 넓고 o가 덜 떠올라 위첨자로 보이지 않는다. */
const SMALL: WordCut = {
  track: 7, afterM: 18, gap: 16,
  first: { rx: 52, ry: 53, cy: 89, tilt: 0, side: 25, flat: 20 },
  second: { rx: 52, ry: 51, cy: 59, tilt: -9, side: 25, flat: 20 },
};

/** 심볼 "얹힌 o". [떠오른 o, 받침돌]의 순서다. 크기마다 따로 그렸다. */
interface Symbol { size: number; paths: [string, string] }
const SYMBOLS = {
  large: { size: 96, paths: [ring(54, { rx: 34, ry: 28.5, cy: 34.5, tilt: -16, side: 17.5, flat: 13.5 }), oval(47, 79.5, 40, 12.5, { up: 0.62, down: 0.62, lean: -0.14 })] },
  middle: { size: 32, paths: [ring(18, { rx: 11.2, ry: 9.6, cy: 11, tilt: -14, side: 5.7, flat: 4.6 }), oval(15.5, 27, 13.5, 4, { up: 0.64, down: 0.62, lean: -0.1 })] },
  small: { size: 16, paths: [ring(8.8, { rx: 5.7, ry: 5.2, cy: 5.2, tilt: -8, side: 3.1, flat: 2.7 }), oval(7.8, 13.5, 6.8, 2, { up: 0.7, down: 0.7 })] },
} satisfies Record<string, Symbol>;

const symbolFor = (px: number): Symbol => (px <= 20 ? SYMBOLS.small : px <= 48 ? SYMBOLS.middle : SYMBOLS.large);
const pathTags = (paths: string[]): string => paths.map((d) => `<path d="${d}"/>`).join("");
const svg = (viewBox: string, body: string, px?: number): string => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}"${px ? ` width="${px}" height="${px}"` : ""}><title>StackMooa</title>${body}</svg>\n`;
/** 심볼을 px 크기의 칸 가운데에 share만큼 채워 넣는다. */
function placed(symbol: Symbol, px: number, share: number, fill: string): string {
  const scale = (px * share) / symbol.size;
  const shift = (px * (1 - share)) / 2;
  return `<g transform="translate(${Number(shift.toFixed(3))} ${Number(shift.toFixed(3))}) scale(${Number(scale.toFixed(4))})" fill="${fill}">${pathTags(symbol.paths)}</g>`;
}
const wordSvg = ({ viewBox, paths }: Drawing): string => svg(viewBox, `<g fill="currentColor">${paths.map(({ x, d }) => `<path transform="translate(${x} 0)" d="${d}"/>`).join("")}</g>`);

function symbolFiles(): [string, string][] {
  const sized = [16, 20, 24, 32].map((px): [string, string] => [`symbol-${px}.svg`, svg(`0 0 ${px} ${px}`, placed(symbolFor(px), px, 1, "currentColor"), px)]);
  const large = (fill: string): string => svg("0 0 96 96", placed(SYMBOLS.large, 96, 1, fill));
  return [...sized, ["symbol.svg", large("currentColor")], ["symbol-color.svg", large(TILE)], ["symbol-color-dark.svg", large("#7FDCD1")]];
}

function appIconFiles(): [string, string][] {
  const small = [16, 20, 24, 32].map((px): [string, string] => [`app-icon-windows-${px}.svg`, svg(`0 0 ${px} ${px}`, `<rect width="${px}" height="${px}" rx="${Number((px * 0.27).toFixed(2))}" fill="${TILE}"/>${placed(symbolFor(px), px, 0.75, ON_TILE)}`, px)]);
  const pebble = "M22 1H43C56 1 63 8 63 20V43C63 56 56 63 43 63H20C8 63 1 56 1 44V21C1 8 8 1 22 1Z";
  return [...small,
    ["app-icon-windows.svg", svg("0 0 64 64", `<path d="${pebble}" fill="${TILE}"/>${placed(SYMBOLS.large, 64, 0.64, ON_TILE)}`)],
    ["app-icon-macos.svg", svg("0 0 1024 1024", `<rect x="100" y="100" width="824" height="824" rx="185.4" fill="${TILE}"/>${placed(SYMBOLS.large, 1024, 0.52, ON_TILE)}`)]];
}

function trayFiles(): [string, string][] {
  return readdirSync(TRAY_BADGES).flatMap((group) => readdirSync(join(TRAY_BADGES, group)).map((file): [string, string] => {
    const old = readFileSync(join(TRAY_BADGES, group, file), "utf8");
    const px = Number(/-(\d+)\.svg$/.exec(file)?.[1]);
    const next = old.replace(/(<g fill="[^"]+"[^>]*>).*?<\/g>/, (_, open: string) => `${open}${placed(symbolFor(px), px, 1, "inherit").replace(' fill="inherit"', "")}</g>`);
    if (!px || next === old) throw new Error(`트레이 그림에서 심볼을 찾지 못했다: ${group}/${file}`);
    return [join("tray", group, file), next];
  }));
}

function main(): void {
  const [large, small] = [word(LARGE), word(SMALL)];
  const files: [string, string][] = [["wordmark.svg", wordSvg(large)], ["wordmark-small.svg", wordSvg(small)], ...symbolFiles(), ...appIconFiles(), ...trayFiles()];
  for (const [name, content] of files) {
    mkdirSync(dirname(join(OUT, name)), { recursive: true });
    writeFileSync(join(OUT, name), content);
  }
  const data = { large: SYMBOLS.large, small: SYMBOLS.middle, word: large, wordSmall: small };
  writeFileSync(join(HERE, "design/logo.js"), `// build-logo.ts가 만든 파일이다. 직접 고치지 않는다.\nconst LOGO = ${JSON.stringify(data)};\n`);
  writeFileSync(APP, `// scripts/stage1/build-logo.ts가 만든 파일이다. 직접 고치지 않는다.\nexport const LOGO = ${JSON.stringify(data)};\n`);
  console.log(`로고 SVG ${files.length}개를 썼다`);
}

main();
