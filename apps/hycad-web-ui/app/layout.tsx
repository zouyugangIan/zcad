import type { ReactNode } from "react";
import "./globals.css";

export const metadata = {
  title: "HyCAD Unified Frontend",
  description: "Next + Tauri v2 unified frontend"
};

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="zh-CN">
      <body>{children}</body>
    </html>
  );
}
