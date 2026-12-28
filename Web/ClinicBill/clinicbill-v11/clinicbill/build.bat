@echo off
cd /d "%~dp0"
set "API_URL=/api/v1"
pushd ui
dx build --release --platform web || (popd & echo UI build failed & pause & exit /b 1)
popd
cargo build --release -p server --features embed || (echo Server build failed & pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\clinicbill.exe dist\ >nul
echo Done: dist\clinicbill.exe
pause
