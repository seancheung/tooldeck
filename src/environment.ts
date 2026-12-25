export interface EnvironmentError {
  line: number;
  message: string;
}

export function formatEnvironment(variables: Record<string, string>) {
  return Object.entries(variables).map(([key, value]) => key + '=' + value).join('\n');
}

// Split only on the first equals sign. Quotes, spaces and shell syntax in values are literal.
export function parseEnvironment(text: string, windows: boolean):
  { variables: Record<string, string> } | { error: EnvironmentError } {
  const entries: [string, string][] = [];
  const seen = new Set<string>();
  for (const [index, row] of text.split(/\r?\n/).entries()) {
    if (!row.trim()) continue;
    const line = index + 1;
    const separator = row.indexOf('=');
    const name = row.slice(0, separator).trim();
    if (separator < 1 || !/^[a-zA-Z_][a-zA-Z_0-9]*$/.test(name) || /[\0\r]/.test(row)) {
      return {error: {line, message: 'Line {line} needs NAME=value. Use letters, digits and underscores, starting with a letter or underscore.'}};
    }
    if (/^TOOLDECK_/i.test(name)) {
      return {error: {line, message: 'Line {line} uses the reserved TOOLDECK_ prefix.'}};
    }
    const key = windows ? name.toUpperCase() : name;
    if (seen.has(key)) return {error: {line, message: 'Line {line} repeats a variable name.'}};
    seen.add(key);
    entries.push([name, row.slice(separator + 1)]);
  }
  return {variables: Object.fromEntries(entries)};
}
