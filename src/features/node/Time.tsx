import type { Stamp } from "./stamp.ts";

export const Time = ({ stamp: { at, text } }: { stamp: Stamp }) => <time dateTime={at}>{text}</time>;
