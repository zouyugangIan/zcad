const DEFAULT_FONT_CHAIN = [
  "Noto Sans CJK SC",
  "Noto Sans Symbols 2",
  "Inter",
  "Segoe UI",
  "sans-serif"
];

export function resolveFontChain(primary: string, fallbacks: string[]): string[] {
  const normalized = [primary, ...fallbacks, ...DEFAULT_FONT_CHAIN]
    .map((item) => item.trim())
    .filter(Boolean);

  return [...new Set(normalized)];
}

export function buildCssFontFamily(primary: string, fallbacks: string[]): string {
  return resolveFontChain(primary, fallbacks)
    .map((item) => (item.includes(" ") ? `"${item}"` : item))
    .join(", ");
}

export function normalizeTextForExport(content: string): string {
  return content.replace(/\r\n/g, "\n").replace(/\t/g, " ").trimEnd();
}

export function compareTextExportParity(web: string, desktop: string): {
  equal: boolean;
  normalizedWeb: string;
  normalizedDesktop: string;
} {
  const normalizedWeb = normalizeTextForExport(web);
  const normalizedDesktop = normalizeTextForExport(desktop);
  return {
    equal: normalizedWeb === normalizedDesktop,
    normalizedWeb,
    normalizedDesktop
  };
}
