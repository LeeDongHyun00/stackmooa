import type { ClayState } from "./places.ts";

const FILES = import.meta.glob<string>("../../assets/clay/*.webp", { eager: true, import: "default", query: "?url" });

/** Frame in which every thing was photographed, in units of the map: its size, and where the middle of the plate is in it. */
export const PHOTO = { width: 3.4 * (560 / 480), height: 3.4, x: 0.3, y: 0.6 * Math.cos(Math.PI / 6) };

/** A place without a picture of its own looks like "other". */
export function clayOf(kind: string, state: ClayState, theme: "light" | "dark"): string {
  const name = kind.split(".").at(-1) ?? kind;
  const find = (thing: string): string | undefined => FILES[`../../assets/clay/${thing}-${state}-${theme}.webp`];
  return find(name) ?? find("other") ?? "";
}
