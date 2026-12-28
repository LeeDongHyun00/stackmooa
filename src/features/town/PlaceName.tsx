import type { CSSProperties } from "react";
import { StateMark } from "../state/StateMark.tsx";
import type { TownPlaceContent } from "./content.ts";

/** The name under a place, with the mark of its state. So no state is told by colour alone. */
export function PlaceName({ content: { mark, tone, hasTodo }, name, style }: { content: TownPlaceContent; name: string; style: CSSProperties }) {
  return (
    <span className="town-name" style={style}>
      {mark && <StateMark mark={mark} tone={tone} size={18} />}
      {hasTodo && <i className="todo-dot" />}
      <span>{name}</span>
    </span>
  );
}
