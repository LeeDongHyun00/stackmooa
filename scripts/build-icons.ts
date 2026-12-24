// 로고 SVG에서 앱 아이콘과 트레이 그림을 만든다. 결과는 저장소에 둔다.
// 다시 만들기: node scripts/build-icons.ts
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { Resvg } from "@resvg/resvg-js";

const LOGO = new URL("../docs/stage1/design/logo/", import.meta.url);
const OUT = new URL("../src-tauri/icons/", import.meta.url);
/** 작은 크기는 따로 그린 그림을 쓴다. */
const DRAWN_SMALL = [16, 20, 24, 32];
const ICO_SIZES = [...DRAWN_SMALL, 48, 64, 256];
const ICNS_TYPES: [type: string, size: number][] = [["ic11", 32], ["ic12", 64], ["ic07", 128], ["ic13", 256], ["ic08", 256], ["ic14", 512], ["ic09", 512], ["ic10", 1024]];
const BIG_ICO = 256;

function png(file: string, size: number): Buffer {
  const svg = readFileSync(new URL(file, LOGO), "utf8");
  return new Resvg(svg, { fitTo: { mode: "width", value: size } }).render().asPng();
}

function ico(images: { size: number; data: Buffer }[]): Buffer {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(({ size, data }, index) => {
    const at = 6 + 16 * index;
    const edge = size === BIG_ICO ? 0 : size;
    head.writeUInt8(edge, at);
    head.writeUInt8(edge, at + 1);
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(data.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([head, ...images.map(({ data }) => data)]);
}

function icnsPart(type: string, data: Buffer): Buffer {
  const head = Buffer.alloc(8);
  head.write(type, 0, "ascii");
  head.writeUInt32BE(data.length + 8, 4);
  return Buffer.concat([head, data]);
}

const write = (name: string, data: Buffer): void => writeFileSync(new URL(name, OUT), data);

mkdirSync(new URL("tray/", OUT), { recursive: true });
const windowsIcon = (size: number): Buffer => png(DRAWN_SMALL.includes(size) ? `app-icon-windows-${size}.svg` : "app-icon-windows.svg", size);
write("icon.ico", ico(ICO_SIZES.map((size) => ({ size, data: windowsIcon(size) }))));
write("icon.icns", icnsPart("icns", Buffer.concat(ICNS_TYPES.map(([type, size]) => icnsPart(type, png("app-icon-macos.svg", size))))));
write("128x128.png", windowsIcon(128));
for (const theme of ["windows-light", "windows-dark"]) {
  for (const size of DRAWN_SMALL) write(`tray/${theme}-unknown-${size}.png`, png(`tray/${theme}/unknown-${size}.svg`, size));
}
write("tray/macos-template-unknown-36.png", png("tray/macos-template/unknown-36.svg", 36));
