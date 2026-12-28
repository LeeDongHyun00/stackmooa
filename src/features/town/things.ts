import type { ClayState } from "../flow/places.ts";
import { PHOTO } from "../flow/clay.ts";

const FILES = import.meta.glob<string>("../../assets/things/*.webp", { eager: true, import: "default", query: "?url" });

/** Radius of a ring in units of the photo */
const UNIT = 1.58;

/** The picture of a place without its plate. A place without one of its own looks like "other". */
export function thingOf(kind: string, state: ClayState, theme: "light" | "dark"): string {
  const name = kind.split(".").at(-1) ?? kind;
  const find = (thing: string): string | undefined => FILES[`../../assets/things/${thing}-${state}-${theme}.webp`];
  return find(name) ?? find("other") ?? "";
}

/** Where the picture lies when the middle of the plate is at x and y */
export function photoAt(x: number, y: number, R: number): { x: number; y: number; width: number; height: number } {
  const unit = R / UNIT;
  const [width, height] = [PHOTO.width * unit, PHOTO.height * unit];
  return { x: x - width / 2 + PHOTO.x * unit, y: y - height / 2 - PHOTO.y * unit, width, height };
}
