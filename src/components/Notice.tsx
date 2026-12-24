import type { ReactNode } from "react";
import { Mark, type Tone } from "../design/Mark.tsx";

interface NoticeProps {
  tone: Tone;
  title: string;
  children?: ReactNode;
  actions?: ReactNode;
}

/** 위험도를 배경과 표시의 모양이 함께 말하는 작은 카드 */
export function Notice({ tone, title, children, actions }: NoticeProps) {
  return (
    <section className="notice" data-tone={tone}>
      <Mark tone={tone} />
      <div>
        <h2>{title}</h2>
        {children}
        {actions && <div className="row">{actions}</div>}
      </div>
    </section>
  );
}
