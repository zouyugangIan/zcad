const https = require('https');
const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

// 使用 PowerShell 生成自签名证书
function generateCertWindows() {
    const certPath = path.join(__dirname, 'cert.pem');
    const keyPath = path.join(__dirname, 'key.pem');
    const pfxPath = path.join(__dirname, 'cert.pfx');
    
    if (!fs.existsSync(certPath) || !fs.existsSync(keyPath)) {
        console.log('Generating self-signed certificate with PowerShell...');
        try {
            // 生成 PFX 证书
            execSync(`powershell -Command "$cert = New-SelfSignedCertificate -DnsName 'localhost' -CertStoreLocation 'Cert:\\CurrentUser\\My'; $pwd = ConvertTo-SecureString -String 'password' -Force -AsPlainText; Export-PfxCertificate -Cert $cert -FilePath 'cert.pfx' -Password $pwd"`, {
                cwd: __dirname,
                stdio: 'inherit'
            });
            
            // 转换为 PEM 格式需要 OpenSSL，直接读取 PFX
            console.log('Certificate generated: cert.pfx');
            console.log('Reading PFX certificate...');
            
            const pfx = fs.readFileSync(pfxPath);
            return { pfx, passphrase: 'password' };
        } catch (e) {
            console.error('Failed to generate certificate:', e.message);
            process.exit(1);
        }
    }
    
    return {
        key: fs.readFileSync(keyPath),
        cert: fs.readFileSync(certPath)
    };
}

const options = generateCertWindows();

const server = https.createServer(options, (req, res) => {
    let filePath = '.' + req.url;
    if (filePath === './') filePath = './index.html';
    
    const extname = path.extname(filePath);
    const contentType = {
        '.html': 'text/html',
        '.js': 'text/javascript',
        '.wasm': 'application/wasm',
        '.css': 'text/css',
        '.json': 'application/json',
        '.dxf': 'application/dxf'
    }[extname] || 'application/octet-stream';
    
    fs.readFile(filePath, (error, content) => {
        if (error) {
            res.writeHead(404);
            res.end('404 Not Found');
        } else {
            res.writeHead(200, { 
                'Content-Type': contentType,
                'Cross-Origin-Embedder-Policy': 'require-corp',
                'Cross-Origin-Opener-Policy': 'same-origin'
            });
            res.end(content, 'utf-8');
        }
    });
});

const PORT = 8443;
server.listen(PORT, '0.0.0.0', () => {
    console.log(`HTTPS Server running at https://localhost:${PORT}/`);
    console.log(`Also accessible at https://192.168.x.x:${PORT}/ (replace with your IP)`);
    console.log('Note: You will see a security warning. Click "Advanced" -> "Proceed" to continue.');
});
