import { readdirSync, readFileSync } from "node:fs";

const FOLDERS = ["demo", "fixtures/map"].map((one) => new URL(`../../docs/stage1/${one}/`, import.meta.url));

/** Every step of the demos and of the services that no demo has. The steps count from 1, as in the address of the preview. */
export const scenes = (): { demo: string; step: number }[] =>
  FOLDERS.flatMap((folder) => readdirSync(folder).filter((one) => one.endsWith(".json")).flatMap((file) => {
    const { id, steps } = JSON.parse(readFileSync(new URL(file, folder), "utf8")) as { id: string; steps: unknown[] };
    return steps.map((_, i) => ({ demo: id, step: i + 1 }));
  }));
