#!/usr/bin/env python3
"""
Simple HTTP server with proper MIME types for WebAssembly
"""
import http.server
import socketserver
import sys

PORT = 8080

class WasmHandler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        # Add CORS headers for network access
        self.send_header('Access-Control-Allow-Origin', '*')
        self.send_header('Access-Control-Allow-Methods', 'GET, POST, OPTIONS')
        self.send_header('Access-Control-Allow-Headers', '*')
        self.send_header('Cross-Origin-Opener-Policy', 'same-origin')
        self.send_header('Cross-Origin-Embedder-Policy', 'require-corp')
        super().end_headers()
    
    def guess_type(self, path):
        # Ensure correct MIME types for WebAssembly
        if path.endswith('.wasm'):
            return 'application/wasm'
        elif path.endswith('.js'):
            return 'application/javascript'
        elif path.endswith('.mjs'):
            return 'application/javascript'
        return super().guess_type(path)

if __name__ == '__main__':
    with socketserver.TCPServer(("0.0.0.0", PORT), WasmHandler) as httpd:
        print(f"Server running at:")
        print(f"  - http://localhost:{PORT}/")
        print(f"  - http://127.0.0.1:{PORT}/")
        print(f"  - http://192.168.31.158:{PORT}/ (network)")
        print(f"\nPress Ctrl+C to stop")
        try:
            httpd.serve_forever()
        except KeyboardInterrupt:
            print("\nServer stopped")
            sys.exit(0)
