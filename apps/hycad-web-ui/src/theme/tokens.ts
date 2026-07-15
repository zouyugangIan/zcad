export interface ThemeTokens {
  colors: {
    background: string;
    panel: string;
    text: string;
    accent: string;
    border: string;
  };
  spacing: {
    xs: number;
    sm: number;
    md: number;
    lg: number;
  };
  font: {
    family: string;
    size: number;
  };
}

export const darkCadTheme: ThemeTokens = {
  colors: {
    background: "#0e1116",
    panel: "#161b22",
    text: "#e6edf3",
    accent: "#4ea1ff",
    border: "#30363d"
  },
  spacing: {
    xs: 4,
    sm: 8,
    md: 12,
    lg: 16
  },
  font: {
    family:
      '"Inter Variable", "Noto Sans SC Variable", "Segoe UI", system-ui, sans-serif',
    size: 14
  }
};
