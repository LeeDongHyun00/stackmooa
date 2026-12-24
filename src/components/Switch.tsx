import { useId } from "react";

interface SwitchProps {
  label: string;
  note: string;
  isOn: boolean;
  onChange: (isOn: boolean) => void;
}

export function Switch({ label, note, isOn, onChange }: SwitchProps) {
  const id = useId();
  return (
    <div className="switch">
      <label htmlFor={id}>{label}</label>
      {/* oxlint-disable-next-line jsx-a11y/role-has-required-aria-props -- 체크박스는 checked가 aria-checked를 대신한다 */}
      <input id={id} type="checkbox" role="switch" checked={isOn} aria-describedby={`${id}-note`} onChange={(event) => onChange(event.target.checked)} />
      <p id={`${id}-note`} className="small soft">{note}</p>
    </div>
  );
}
