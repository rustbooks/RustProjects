@echo off
cd /d "%~dp0"

for %%T in (cargo dx) do (
  where %%T >nul 2>nul || (echo %%T not found. See README.md & pause & exit /b 1)
)

if not exist .env (
  copy .env.example .env >nul
  echo Set ADMIN_PASSWORD ^(12+ characters^), save, then close Notepad.
  notepad .env
)


start "ClinicBill server" cmd /k cargo run --release -p server
start "ClinicBill UI" /d "%~dp0ui" cmd /k dx serve --port 8080 --addr 127.0.0.1

echo Wait for both windows to finish building, then open http://127.0.0.1:8080
pause
