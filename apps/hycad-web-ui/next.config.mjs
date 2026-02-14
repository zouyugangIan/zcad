/** @type {import('next').NextConfig} */
const nextConfig = {
  output: "export",
  images: {
    unoptimized: true
  },
  experimental: {
    optimizePackageImports: ["@tauri-apps/plugin-dialog", "@tauri-apps/plugin-fs"]
  }
};

export default nextConfig;
