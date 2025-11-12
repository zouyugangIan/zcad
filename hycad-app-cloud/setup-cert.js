#!/usr/bin/env bun
/**
 * Generate self-signed certificate for HTTPS server
 */
import forge from 'node-forge';
import { writeFileSync, existsSync } from 'fs';
import { networkInterfaces } from 'os';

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

// Check if certificates already exist
if (existsSync('cert.pem') && existsSync('key.pem')) {
  console.log('✅ Certificates already exist (cert.pem, key.pem)');
  process.exit(0);
}

console.log('📜 Generating self-signed certificate...');

const pki = forge.pki;

// Generate keypair
console.log('   Generating RSA keypair (2048 bits)...');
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

// Add SAN extension for multiple domains/IPs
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
console.log('   Signing certificate...');
cert.sign(keys.privateKey, forge.md.sha256.create());

// Save to files
const pemCert = pki.certificateToPem(cert);
const pemKey = pki.privateKeyToPem(keys.privateKey);

writeFileSync('cert.pem', pemCert);
writeFileSync('key.pem', pemKey);

console.log('✅ Certificate generated successfully!');
console.log(`   Files: cert.pem, key.pem`);
console.log(`   Valid for: localhost, 127.0.0.1, ${localIP}`);
console.log(`   Expires: ${cert.validity.notAfter.toLocaleDateString()}`);
