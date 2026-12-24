// 작은 JSON Schema 검사기. src-tauri/src/contracts/export가 쓰는 키워드만 안다. 모르는 키워드를 만나면 조용히 넘기지 않고 멈춘다.

export type Schema = Record<string, unknown>;
export type Schemas = Record<string, Schema>;

const KNOWN = new Set([
  "type", "enum", "properties", "required", "additionalProperties", "propertyNames", "items", "prefixItems",
  "minItems", "maxItems", "pattern", "minimum", "maximum", "anyOf", "$ref", "description",
]);

function typeOf(value: unknown): string {
  if (value === null) return "null";
  return Array.isArray(value) ? "array" : typeof value;
}

function hasType(value: unknown, type: string): boolean {
  return type === "integer" ? Number.isInteger(value) : typeOf(value) === type;
}

function resolve(ref: string, file: string, schemas: Schemas): { schema: Schema; file: string } {
  const [target, path] = ref.split("#/$defs/");
  const next = target || file;
  const schema = (schemas[next]?.$defs as Schemas | undefined)?.[path ?? ""];
  if (!schema) throw new Error(`찾을 수 없는 $ref: ${ref}`);
  return { schema, file: next };
}

function checkObject(schema: Schema, value: Record<string, unknown>, at: string, file: string, schemas: Schemas): string[] {
  const properties = (schema.properties ?? {}) as Schemas;
  const missing = ((schema.required ?? []) as string[]).filter((name) => !(name in value)).map((name) => `${at}: ${name}이(가) 없다`);
  const inner = Object.entries(value).flatMap(([name, item]) => {
    const here = `${at}.${name}`;
    const nameErrors = schema.propertyNames ? validate(schema.propertyNames as Schema, name, `${here}(이름)`, file, schemas) : [];
    if (Object.hasOwn(properties, name)) return [...nameErrors, ...validate(properties[name]!, item, here, file, schemas)];
    if (schema.additionalProperties === false) return [`${here}: 모르는 필드`];
    const extra = schema.additionalProperties as Schema | undefined;
    return extra ? [...nameErrors, ...validate(extra, item, here, file, schemas)] : nameErrors;
  });
  return [...missing, ...inner];
}

function checkArray(schema: Schema, value: unknown[], at: string, file: string, schemas: Schemas): string[] {
  const errors: string[] = [];
  if (value.length < Number(schema.minItems ?? 0)) errors.push(`${at}: 항목이 ${schema.minItems}개보다 적다`);
  if (value.length > Number(schema.maxItems ?? Infinity)) errors.push(`${at}: 항목이 ${schema.maxItems}개보다 많다`);
  const prefix = (schema.prefixItems ?? []) as Schema[];
  return errors.concat(value.flatMap((item, i) => {
    const rule = prefix[i] ?? (schema.items as Schema | undefined);
    return rule ? validate(rule, item, `${at}[${i}]`, file, schemas) : [];
  }));
}

function checkAnyOf(options: Schema[], value: unknown, at: string, file: string, schemas: Schemas): string[] {
  const results = options.map((option) => validate(option, value, at, file, schemas));
  if (results.some((errors) => errors.length === 0)) return [];
  // 가장 가까운 후보의 오류를 보여 줘야 고칠 곳을 찾을 수 있다.
  const closest = results.reduce((best, errors) => (errors.length < best.length ? errors : best));
  return [`${at}: 허용된 모양 중 맞는 것이 없다`, ...closest.map((error) => `  ${error}`)];
}

export function validate(schema: Schema, value: unknown, at: string, file: string, schemas: Schemas): string[] {
  const unknown = Object.keys(schema).find((key) => !KNOWN.has(key));
  if (unknown) throw new Error(`검사기가 모르는 스키마 키워드: ${unknown}`);
  const errors: string[] = [];
  if (schema.$ref) {
    const next = resolve(schema.$ref as string, file, schemas);
    errors.push(...validate(next.schema, value, at, next.file, schemas));
  }
  if (schema.anyOf) errors.push(...checkAnyOf(schema.anyOf as Schema[], value, at, file, schemas));
  if (schema.enum && !(schema.enum as unknown[]).includes(value)) errors.push(`${at}: 허용되지 않은 값 ${JSON.stringify(value)}`);
  if (schema.type && !hasType(value, schema.type as string)) return [...errors, `${at}: ${schema.type}이어야 하는데 ${typeOf(value)}이다`];
  if (typeof value === "number") {
    if (!Number.isFinite(value)) errors.push(`${at}: 숫자가 아니다`);
    if (value < Number(schema.minimum ?? -Infinity)) errors.push(`${at}: ${schema.minimum}보다 작다`);
    if (value > Number(schema.maximum ?? Infinity)) errors.push(`${at}: ${schema.maximum}보다 크다`);
  }
  if (typeof value === "string" && schema.pattern && !new RegExp(schema.pattern as string, "u").test(value)) errors.push(`${at}: 모양이 맞지 않는 글자 ${JSON.stringify(value)}`);
  if (Array.isArray(value)) errors.push(...checkArray(schema, value, at, file, schemas));
  else if (typeOf(value) === "object") errors.push(...checkObject(schema, value as Record<string, unknown>, at, file, schemas));
  return errors;
}

/** 예: check("rules.schema.json", "RuleFile", data, schemas) */
export function check(file: string, name: string, value: unknown, schemas: Schemas): string[] {
  return validate({ $ref: `#/$defs/${name}` }, value, "$", file, schemas);
}
