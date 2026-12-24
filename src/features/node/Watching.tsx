import { StateMark } from "../state/StateMark.tsx";
import type { Section } from "./content.ts";

/** 이곳을 볼 때 살펴보는 항목과, 지금 읽지 못하는 항목. 못 읽는 것이 있으면 펼쳐 둔다. */
export function Watching({ section: { title, unread, rows } }: { section: Extract<Section, { type: "watching" }> }) {
  return (
    <details className="node-section node-watching" open={unread !== null}>
      <summary><h3>{title}</h3>{unread && <span className="small soft">{unread}</span>}</summary>
      <ul>
        {rows.map(({ key, name, isUnread, word, notes }) => (
          <li key={key} data-unread={isUnread}>
            <span>{name}</span>
            <span className="node-word">{isUnread && <StateMark kind="unknown" />}<b>{word}</b></span>
            {notes.map((note) => <span key={note} className="small soft">{note}</span>)}
          </li>
        ))}
      </ul>
    </details>
  );
}
