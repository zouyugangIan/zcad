#!/usr/bin/env node
/**
 * HTTPS server for WebGPU with network access support
 * WebGPU requires HTTPS for non-localhost access
 */
import https from 'https';
import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import os from 'os';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PORT = 8443;

// Get local IP address
function getLocalIP() {
  const interfaces = os.networkInterfaces();
  for (const name of Object.keys(interfaces)) {
    for (const iface of interfaces[name]) {
      if (iface.family === 'IPv4' && !iface.internal) {
        return iface.address;
      }
    }
  }
  return 'localhost';
}

// Generate self-signed certificate if not exists
async function ensureCertificate() {
  const certPath = path.join(__dirname, 'cert.pem');
  const keyPath = path.join(__dirname, 'key.pem');
  
  if (!fs.existsSync(certPath) || !fs.existsSync(keyPath)) {
    console.log('📜 Generating self-signed certificate...');
    try {
      // Use node-forge to generate certificate (no OpenSSL needed)
      const { default: forge } = await import('node-forge');
      const pki = forge.pki;
      
      // Generate keypair
      console.log('   Generating RSA keypair...');
      const keys = pki.rsa.generateKeyPair(2048);
      
      // Create certificate
      const cert = pki.createCertificate();
      cert.publicKey = keys.publicKey;
      cert.serialNumber = '01';
      cert.validity.notBefore = new Date();
      cert.validity.notAfter = new Date();
      cert.validity.notAfter.setFullYear(cert.validity.notBefore.getFullYear() + 1);
      
      const localIP = getLocalIP();
      
      const attrs = [{
        name: 'commonName',
        value: 'localhost'
      }, {
        name: 'countryName',
        value: 'US'
      }, {
        name: 'organizationName',
        value: 'Hy-CAD Development'
      }];
      
      cert.setSubject(attrs);
      cert.setIssuer(attrs);
      
      // Add SAN extension
      cert.setExtensions([{
        name: 'basicConstraints',
        cA: true
      }, {
        name: 'keyUsage',
        keyCertSign: true,
        digitalSignature: true,
        keyEncipherment: true
      }, {
        name: 'subjectAltName',
        altNames: [{
          type: 2, // DNS
          value: 'localhost'
        }, {
          type: 7, // IP
          ip: '127.0.0.1'
        }, {
          type: 7, // IP
          ip: localIP
        }]
      }]);
      
      // Self-sign
      cert.sign(keys.privateKey, forge.md.sha256.create());
      
      // Save to files
      fs.writeFileSync(certPath, pki.certificateToPem(cert));
      fs.writeFileSync(keyPath, pki.privateKeyToPem(keys.privateKey));
      
      console.log('✅ Certificate generated successfully!');
      console.log(`   Valid for: localhost, 127.0.0.1, ${localIP}\n`);
    } catch (e) {
      console.error('❌ Failed to generate certificate.');
      console.error('   Please run: npm install node-forge');
      console.error('   Error:', e.message);
      process.exit(1);
    }
  }
  
  return {
    key: fs.readFileSync(keyPath),
    cert: fs.readFileSync(certPath)
  };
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

const options = await ensureCertificate();

const server = https.createServer(options, (req, res) => {
  let filePath = '.' + req.url;
  if (filePath === './') {
    filePath = './index.html';
  }

  const extname = String(path.extname(filePath)).toLowerCase();
  const contentType = mimeTypes[extname] || 'application/octet-stream';

  fs.readFile(filePath, (error, content) => {
    if (error) {
      if (error.code === 'ENOENT') {
        res.writeHead(404, { 'Content-Type': 'text/html' });
        res.end('<h1>404 Not Found</h1>', 'utf-8');
      } else {
        res.writeHead(500);
        res.end('Server Error: ' + error.code, 'utf-8');
      }
    } else {
      // Headers for WebGPU and WebAssembly
      const headers = {
        'Content-Type': contentType,
        'Cross-Origin-Opener-Policy': 'same-origin',
        'Cross-Origin-Embedder-Policy': 'require-corp',
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
        'Access-Control-Allow-Headers': '*',
        'Cache-Control': 'no-cache'
      };
      
      res.writeHead(200, headers);
      res.end(content, 'utf-8');
    }
  });
});

const localIP = getLocalIP();

// Wrap server startup in async IIFE
(async () => {
  const options = await ensureCertificate();
  
  const server = https.createServer(options, (req, res) => {
    let filePath = '.' + req.url;
    if (filePath === './') {
      filePath = './index.html';
    }

    const extname = String(path.extname(filePath)).toLowerCase();
    const contentType = mimeTypes[extname] || 'application/octet-stream';

    fs.readFile(filePath, (error, content) => {
      if (error) {
        if (error.code === 'ENOENT') {
          res.writeHead(404, { 'Content-Type': 'text/html' });
          res.end('<h1>404 Not Found</h1>', 'utf-8');
        } else {
          res.writeHead(500);
          res.end('Server Error: ' + error.code, 'utf-8');
        }
      } else {
        // Headers for WebGPU and WebAssembly
        const headers = {
          'Content-Type': contentType,
          'Cross-Origin-Opener-Policy': 'same-origin',
          'Cross-Origin-Embedder-Policy': 'require-corp',
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
          'Access-Control-Allow-Headers': '*',
          'Cache-Control': 'no-cache'
        };
        
        res.writeHead(200, headers);
        res.end(content, 'utf-8');
      }
    });
  });

server.listen(PORT, '0.0.0.0', () => {
  console.log('🚀 Hy-CAD Cloud HTTPS Server running!\n');
  console.log('📍 Access URLs:');
  console.log(`   Local:   https://localhost:${PORT}/`);
  console.log(`   Network: https://${localIP}:${PORT}/\n`);
  console.log('⚠️  IMPORTANT for network access:');
  console.log('   1. Open Chrome Canary on your phone/other device');
  console.log(`   2. Visit: https://${localIP}:${PORT}/`);
  console.log('   3. Click "Advanced" → "Proceed to unsafe"');
  console.log('   4. The certificate warning is normal for self-signed certs\n');
  console.log('✅ WebGPU requirements:');
  console.log('   ✓ HTTPS enabled');
  console.log('   ✓ Cross-origin headers configured');
  console.log('   ✓ Network access ready\n');
  console.log('Press Ctrl+C to stop');
});
})();
