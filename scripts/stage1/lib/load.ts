// docs/stage1의 자료를 읽는다.

import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { CollectorFile, Collector } from "../../../docs/stage1/contracts/collectors.ts";
import type { DemoScenario } from "../../../docs/stage1/contracts/demo.ts";
import type { Budgets, ItemRegistry, PromiseRegistry, RoadRegistry, Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { Rule, RuleFile } from "../../../docs/stage1/contracts/rules.ts";
import type { Texts } from "./format.ts";

export const STAGE1 = join(dirname(fileURLToPath(import.meta.url)), "../../../docs/stage1");

export function readJson<T>(path: string): T {
  try {
    return JSON.parse(readFileSync(join(STAGE1, path), "utf8")) as T;
  } catch (error: unknown) {
    throw new Error(`${path}: ${error instanceof Error ? error.message : "읽을 수 없음"}`);
  }
}

export function jsonFiles(folder: string): string[] {
  return readdirSync(join(STAGE1, folder)).filter((name) => name.endsWith(".json")).sort().map((name) => `${folder}/${name}`);
}

export interface Design {
  vocabulary: Vocabulary;
  budgets: Budgets;
  registry: ItemRegistry;
  promises: PromiseRegistry;
  roads: RoadRegistry;
  collectors: Collector[];
  rules: Rule[];
  texts: { ko: Texts; en: Texts };
}

export function loadDesign(): Design {
  return {
    vocabulary: readJson("registry/vocabulary.json"),
    budgets: readJson("registry/budgets.json"),
    registry: readJson("registry/items.json"),
    promises: readJson("registry/promises.json"),
    roads: readJson("registry/roads.json"),
    collectors: jsonFiles("collectors").flatMap((path) => readJson<CollectorFile>(path).collectors),
    rules: jsonFiles("rules").flatMap((path) => readJson<RuleFile>(path).rules),
    texts: { ko: readJson("locales/ko.json"), en: readJson("locales/en.json") },
  };
}

export function loadDemos(): DemoScenario[] {
  return jsonFiles("demo").map((path) => readJson<DemoScenario>(path));
}
