// 노드 카드(H-3)의 글자 상태와 목록(10-8, 3-5). 무엇을 보일지는 registry/items.json의 card가 정한다.

import type { Message, MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { InventoryObject } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemRegistry, Vocabulary } from "../../../docs/stage1/contracts/registry.ts";
import type { CardFact, CardList } from "../../../docs/stage1/contracts/screen.ts";
import type { Texts } from "./format.ts";
import { nearest, readFact, readObjects, seconds, targetsOf, type World } from "./world.ts";

export interface CardInput { world: World; vocabulary: Vocabulary; registry: ItemRegistry; texts: Texts; now: number }

const LEVELS = { ERROR: 3, WARN: 2, INFO: 1 } as const;

function namesFor({ world, registry }: CardInput, target: string): string[] {
  const kind = world.topology.nodes.find((node) => node.id === target)?.kind
    ?? `group.${world.topology.groups.find((group) => group.id === target)?.provider}`;
  return registry.items.filter((item) => (item.showOn as string[]).includes(kind)).flatMap((item) => item.card);
}

function sourceOf(input: CardInput, on: Vocabulary["facts"][number]["on"], target: string): string | undefined {
  return nearest(input.world, target, on.flatMap((kind) => targetsOf(input.world, kind)))[0];
}

/** 공급자의 값을 아는 낱말이면 번역하고, 모르는 값은 그대로 보여 준다. */
function termOf(value: string | boolean, texts: Texts): MessageParam {
  return Object.hasOwn(texts, `term.${value}`) ? { type: "term", value: String(value) } : { type: "text", value: String(value) };
}

export function cardFacts(input: CardInput, target: string): CardFact[] {
  return namesFor(input, target).flatMap((name): CardFact[] => {
    const entry = input.vocabulary.facts.find((one) => one.name === name);
    if (!entry) return [];
    const source = sourceOf(input, entry.on, target);
    const value = source ? readFact(input.world, name, source, input.now) : undefined;
    const at = input.world.facts.filter((one) => one.fact === name && one.target === source && !one.domain && seconds(one.at) <= input.now).at(-1)?.at ?? null;
    const isKnown = typeof value === "string" || typeof value === "boolean";
    return [{ fact: name, label: { key: `fact.${name}` }, value: isKnown ? termOf(value, input.texts) : null, at }];
  });
}

function titleOf(set: string, groupKey: string, objects: InventoryObject[], texts: Texts): Message {
  const wanted = `advisor.${groupKey}.title`;
  const key = Object.hasOwn(texts, wanted) ? wanted : set.startsWith("advisor.") ? "advisor.unknown.title" : `set.${set}.group`;
  return { key, params: { count: { type: "count", value: objects.length } } };
}

export function cardLists(input: CardInput, target: string): CardList[] {
  return namesFor(input, target).flatMap((name): CardList[] => {
    const entry = input.vocabulary.objectSets.find((one) => one.name === name);
    if (!entry) return [];
    const source = sourceOf(input, entry.on, target);
    const found = source ? readObjects(input.world, name, source, input.now) : undefined;
    const label = { key: `set.${name}` };
    if (!found) return [{ set: name, label, groups: null, at: null }];
    const groups = [...new Set(found.objects.map((one) => one.groupKey))].map((groupKey) => {
      const mine = found.objects.filter((one) => one.groupKey === groupKey);
      const level = mine.map((one) => one.level).toSorted((a, b) => LEVELS[b] - LEVELS[a])[0]!;
      return { groupKey, title: titleOf(name, groupKey, mine, input.texts), level, subjects: mine.map((one) => one.label) };
    });
    return [{ set: name, label, groups: groups.toSorted((a, b) => LEVELS[b.level] - LEVELS[a.level] || a.groupKey.localeCompare(b.groupKey)), at: found.asOf }];
  });
}
