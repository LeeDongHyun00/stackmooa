/** What stands open beside the map. One thing at a time. */
export type Opened = { kind: "place" | "road" | "group"; id: string } | { kind: "guide" | "today" | "monitor" | "problems" };

export const keyOfOpened = (one: Opened): string => ("id" in one ? `${one.kind} ${one.id}` : one.kind);
export const isSame = (one: Opened | null, other: Opened): boolean => one !== null && keyOfOpened(one) === keyOfOpened(other);
