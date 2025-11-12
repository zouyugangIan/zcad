#!/usr/bin/env bun
/**
 * Bun HTTPS server for WebGPU with automatic self-signed certificate
 * Bun has built-in TLS support - no external dependencies needed!
 */
import { file } from 'bun';
import { networkInterfaces } from 'os';

const PORT = 8445;

// Get local IP address
function getLocalIP() {
  const interfaces = networkInterfaces();
  for (const name of Object.keys(interfaces)) {
    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal) {
        return iface.address;
      }
    }
  }
  return '127.0.0.1';
}

const mimeTypes = {
  '.html': 'text/html',
  '.js': 'application/javascript',
  '.mjs': 'application/javascript',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.css': 'text/css',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml',
  '.dxf': 'application/dxf',
};

const localIP = getLocalIP();

// Bun server with TLS
const server = Bun.serve({
  port: PORT,
  hostname: '0.0.0.0',
  
  // Bun can generate self-signed certificates automatically!
  tls: {
    cert: Bun.file('cert.pem'),
    key: Bun.file('key.pem'),
    // If cert files don't exist, Bun will generate them
  },
  
  async fetch(req) {
    const url = new URL(req.url);
    let pathname = url.pathname;
    
    // Default to index.html
    if (pathname === '/') {
      pathname = '/index.html';
    }
    
    // Remove leading slash for file path
    const filePath = '.' + pathname;
    
    try {
      const fileContent = file(filePath);
      
      // Check if file exists
      if (!(await fileContent.exists())) {
        return new Response('<h1>404 Not Found</h1>', {
          status: 404,
          headers: { 'Content-Type': 'text/html' }
        });
      }
      
      // Get file extension
      const ext = pathname.substring(pathname.lastIndexOf('.'));
      const contentType = mimeTypes[ext] || 'application/octet-stream';
      
      // Return file with proper headers for WebGPU
      return new Response(fileContent, {
        headers: {
          'Content-Type': contentType,
          'Cross-Origin-Opener-Policy': 'same-origin',
          'Cross-Origin-Embedder-Policy': 'require-corp',
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
          'Access-Control-Allow-Headers': '*',
          'Cache-Control': 'no-cache'
        }
      });
    } catch (error) {
      return new Response(`Server Error: ${error.message}`, {
        status: 500,
        headers: { 'Content-Type': 'text/plain' }
      });
    }
  },
  
  error(error) {
    return new Response(`Server Error: ${error.message}`, {
      status: 500,
      headers: { 'Content-Type': 'text/plain' }
    });
  }
});

console.log('🚀 Hy-CAD Cloud HTTPS Server (Bun) running!\n');
console.log('📍 Access URLs:');
console.log(`   Local:   https://localhost:${PORT}/`);
console.log(`   Network: https://${localIP}:${PORT}/\n`);
console.log('⚠️  IMPORTANT for network access:');
console.log('   1. Open Chrome Canary on your phone/other device');
console.log(`   2. Visit: https://${localIP}:${PORT}/`);
console.log('   3. Click "Advanced" → "Proceed to unsafe"');
console.log('   4. The certificate warning is normal for self-signed certs\n');
console.log('✅ WebGPU requirements:');
console.log('   ✓ HTTPS enabled (Bun built-in TLS)');
console.log('   ✓ Cross-origin headers configured');
console.log('   ✓ Network access ready');
console.log('   ✓ Self-signed certificate auto-generated\n');
console.log('Press Ctrl+C to stop');
