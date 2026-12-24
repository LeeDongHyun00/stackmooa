import { memo } from "react";
import { StateMark } from "../state/StateMark.tsx";
import type { Stone } from "./map.ts";

const ICONS: Record<string, string> = {
  client: "M12 11.5a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7.5 9c.6-4 3.7-6 7.5-6s6.9 2 7.5 6",
  "vercel.site": "M3.5 5h17v14h-17zM3.5 9.5h17",
  "vercel.functions": "m8.5 7-5 5 5 5m7-10 5 5-5 5",
  "supabase.data_api": "M4 8h13m-3.5-3.5L17 8l-3.5 3.5M20 16H7m3.5-3.5L7 16l3.5 3.5",
  "supabase.auth": "M8.5 14.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9Zm4.3-3H21v4m-4-4v3",
  "supabase.storage": "M4 6h6l2 2.5h8V19H4z",
  "supabase.database": "M5 6.5C5 4.8 8 4 12 4s7 .8 7 2.5S16 9 12 9 5 8.2 5 6.5Zm0 0v11C5 19.2 8 20 12 20s7-.8 7-2.5v-11M5 12c0 1.7 3 2.5 7 2.5s7-.8 7-2.5",
};
const DEFAULT_ICON = "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z";

interface StoneButtonProps {
  stone: Stone;
  name: string;
  isPicked: boolean;
  onPick: (id: string) => void;
  onFocus: (id: string) => void;
}

/** 돌 하나. 누르면 그 돌의 카드가 열린다. */
export const StoneButton = memo(function StoneButton({ stone: { id, kind, box, look, label }, name, isPicked, onPick, onFocus }: StoneButtonProps) {
  return (
    <button
      type="button" className="flow-stone" aria-label={label} aria-haspopup="dialog" data-node={id} data-health={look.mark ?? "ok"} data-picked={isPicked}
      style={{ left: box.left, top: box.top, width: box.right - box.left, height: box.bottom - box.top }}
      onClick={() => onPick(id)} onFocus={() => onFocus(id)}
    >
      <svg className="flow-icon" viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[kind] ?? DEFAULT_ICON} /></svg>
      <span className="flow-stone-name">{name}</span>
      {look.mark && <StateMark kind={look.mark} />}
      {look.hasTodo && <span className="flow-todo" />}
    </button>
  );
});
