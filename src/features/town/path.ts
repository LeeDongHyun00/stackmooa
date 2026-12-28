// Lines of the ground as SVG paths. The ground is drawn from above and then pressed flat, so that roads keep their width at every angle.

import type { Point } from "../flow/geometry.ts";

/** The ground is seen from 30 degrees: a circle is half as deep as wide. */
export const FLAT = 0.5;
/** In radii of a ring: a plate, the width of a road, and how far a thing reaches above the middle of its plate */
export const PLAZA = 1.12;
export const ROAD = 0.5;
export const TALL = 1.2;

/** From the screen to the ground seen from above */
export const ground = ([x, y]: Point): Point => [x, y / FLAT];

const n = (value: number): string => String(Math.round(value * 10) / 10);
const at = ([x, y]: Point): string => `${n(x)} ${n(y)}`;
const towards = ([ax, ay]: Point, [bx, by]: Point, far: number): Point => {
  const length = Math.hypot(bx - ax, by - ay) || 1;
  return [ax + ((bx - ax) / length) * far, ay + ((by - ay) / length) * far];
};
const distance = ([ax, ay]: Point, [bx, by]: Point): number => Math.hypot(bx - ax, by - ay);

/** A line through corners, with every corner rounded */
export function pathThrough(points: readonly Point[], radius: number | readonly number[]): string {
  const last = points.length - 1;
  return points.map((point, i) => {
    if (i === 0) return `M${at(point)}`;
    if (i === last) return `L${at(point)}`;
    const [before, after] = [points[i - 1]!, points[i + 1]!];
    const wanted = typeof radius === "number" ? radius : radius[i - 1]!;
    const round = Math.min(wanted, distance(before, point) / 2, distance(point, after) / 2);
    return `L${at(towards(point, before, round))}Q${at(point)} ${at(towards(point, after, round))}`;
  }).join("");
}

const leftOf = ([ax, ay]: Point, [bx, by]: Point): Point => {
  const length = Math.hypot(bx - ax, by - ay) || 1;
  return [(by - ay) / length, -(bx - ax) / length];
};

/** The two edges of a road that turns at right angles, each as a path. They end at the plates. */
export function edgesOf(line: readonly Point[], width: number, radius: number, plate: number): string[] {
  const last = line.length - 1;
  const half = width / 2;
  const trim = Math.sqrt(plate ** 2 - half ** 2);
  const cut = line.map((point, i): Point => (i === 0 ? towards(point, line[1]!, trim) : i === last ? towards(point, line[last - 1]!, trim) : point));
  return [1, -1].map((side) => {
    const normals = cut.slice(1).map((point, i) => leftOf(cut[i]!, point));
    const moved = cut.map(([x, y], i): Point => {
      const [before, after] = [normals[i - 1], normals[i]];
      const sum = before && after ? [before[0] + after[0], before[1] + after[1]] : (before ?? after)!;
      return [x + side * half * sum[0]!, y + side * half * sum[1]!];
    });
    // The inner edge of a bend is tighter than the outer one.
    const radii = normals.slice(1).map((next, i) => {
      const before = normals[i]!;
      const turn = Math.sign(before[0] * next[1] - before[1] * next[0]);
      return Math.max(1, radius + side * turn * half);
    });
    return pathThrough(moved, radii);
  });
}

export type Piece = readonly [Point, Point];
export const middleOf = ([[ax, ay], [bx, by]]: Piece): Point => [(ax + bx) / 2, (ay + by) / 2];
export const isUpright = ([[ax, ay], [bx, by]]: Piece): boolean => Math.abs(by - ay) > Math.abs(bx - ax);
