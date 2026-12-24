import { memo, useId } from "react";
import { Puck } from "../../design/Puck.tsx";
import { StateMark } from "../state/StateMark.tsx";
import type { Stone } from "./map.ts";

interface StoneButtonProps {
  stone: Stone;
  name: string;
  /** 하는 일을 한마디로. 처음 보는 종류는 null */
  role: string | null;
  isPicked: boolean;
  isNear: boolean;
  onPick: (id: string) => void;
  onFocus: (id: string) => void;
  onBlur: () => void;
  /** 마우스를 올린 돌. 떠나면 null */
  onHover: (id: string | null) => void;
}

/** 돌 하나. 누르면 그 돌의 카드가 열린다. */
export const StoneButton = memo(function StoneButton({ stone: { id, kind, box, look, label }, name, role, isPicked, isNear, onPick, onFocus, onBlur, onHover }: StoneButtonProps) {
  const roleId = useId();
  return (
    <button
      type="button" className="flow-stone" aria-label={label} aria-describedby={role === null ? undefined : roleId} aria-haspopup="dialog" data-node={id} data-health={look.mark ?? "ok"} data-picked={isPicked} data-near={isNear}
      style={{ left: box.left, top: box.top, width: box.right - box.left, height: box.bottom - box.top }}
      onClick={() => onPick(id)} onFocus={() => onFocus(id)} onBlur={onBlur} onPointerEnter={() => onHover(id)} onPointerLeave={() => onHover(null)}
    >
      <Puck kind={kind} />
      <span className="flow-stone-text">
        <span className="flow-stone-name">{name}</span>
        {role !== null && <span id={roleId} className="flow-stone-role">{role}</span>}
      </span>
      {look.mark && <StateMark kind={look.mark} />}
      {look.hasTodo && <span className="flow-todo" />}
    </button>
  );
});
