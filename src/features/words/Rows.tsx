export interface Row { name: string; text: string }

/** A few facts, each with what it is about */
export const Rows = ({ rows }: { rows: Row[] }) => <dl className="nw-rows">{rows.map(({ name, text }) => <div key={`${name} ${text}`}><dt>{name}</dt><dd>{text}</dd></div>)}</dl>;
