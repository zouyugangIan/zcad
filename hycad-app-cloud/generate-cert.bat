@echo off
echo Generating self-signed certificate for HTTPS...
openssl req -x509 -newkey rsa:2048 -nodes -sha256 -subj "/CN=localhost" -keyout key.pem -out cert.pem -days 365
echo Certificate generated: cert.pem and key.pem
pause
