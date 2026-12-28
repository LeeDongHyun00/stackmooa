// What the layers of buttons over the picture share.

import type { Opened } from "../sheet/opened.ts";
import type { TownWords } from "./content.ts";
import type { TownPlan } from "./plan.ts";
import type { Mark } from "./route.ts";

export type Target = { kind: "place" | "road"; id: string } | null;
export interface PartProps { plan: TownPlan; marks: Mark[]; words: TownWords; opened: Opened | null; onOpen: (target: Opened) => void; onPoint: (target: Target) => void }
