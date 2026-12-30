@echo off
cd /d "%~dp0"
set "API_URL=/api/v1"
pushd ui
dx build --release --platform web || (popd & echo UI build failed & pause & exit /b 1)
popd
cargo build --release -p server --features embed || (echo Server build failed & pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\lokseva.exe dist\ >nul
if not exist dist\.env copy .env dist\ >nul
echo Done: dist\lokseva.exe
pause
