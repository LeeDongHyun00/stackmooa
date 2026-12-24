// 그림으로 그릴 수 없는 것들. 글자로 된 상태(플랜, DNS)와 목록(점검 결과, 밖에서 보이는 파일)이다(10-8).

import { useState } from "react";
import { useSpeech } from "../../i18n/texts.ts";
import type { GroupContent, Section } from "./content.ts";
import { Time } from "./Time.tsx";

/** 처음부터 보이는 이름의 수. 나머지는 눌러서 편다. */
const FIRST = 4;

export function Facts({ section: { rows } }: { section: Extract<Section, { type: "facts" }> }) {
  const { t } = useSpeech();
  return (
    <section className="node-section">
      <h3>{t("node_card.facts")}</h3>
      <dl className="node-facts">
        {rows.map(({ key, name, value, readAt }) => (
          <div key={key}>
            <dt>{name}</dt>
            <dd><b>{value}</b>{readAt && <span className="small soft"><Time stamp={readAt} /></span>}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

function Group({ group: { level, title, subjects } }: { group: GroupContent }) {
  const { t } = useSpeech();
  const [isOpen, setIsOpen] = useState(false);
  const rest = subjects.length - FIRST;
  const more = isOpen ? t("node_card.show_less") : t("node_card.show_more", { count: { type: "count", value: rest } });
  return (
    <li>
      {level && <span className="node-level small">{level}</span>}
      <p>{title}</p>
      <ul className="node-subjects">{(isOpen ? subjects : subjects.slice(0, FIRST)).map((one) => <li key={one}>{one}</li>)}</ul>
      {/* 같은 단추가 여럿이라 무엇의 나머지인지 함께 읽는다. */}
      {rest > 0 && <button type="button" className="node-more" aria-label={`${more}, ${title}`} aria-expanded={isOpen} onClick={() => setIsOpen(!isOpen)}>{more}</button>}
    </li>
  );
}

export function KnownList({ section: { title, readAt, note, groups, levelNote } }: { section: Extract<Section, { type: "list" }> }) {
  return (
    <section className="node-section">
      <h3>{title}{readAt && <span className="small soft"><Time stamp={readAt} /></span>}</h3>
      {note && <p>{note}</p>}
      {groups.length > 0 && <ul className="node-groups">{groups.map((one) => <Group key={one.key} group={one} />)}</ul>}
      {levelNote && <p className="small soft">{levelNote}</p>}
    </section>
  );
}
