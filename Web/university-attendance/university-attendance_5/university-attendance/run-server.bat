@echo off
set "ADMIN_EMAIL=admin@university.example"
set "ADMIN_PASSWORD=change-this-long-password"
set "CAMPUS_LAT=17.0000"
set "CAMPUS_LON=75.0000"
set "CAMPUS_RADIUS_M=300"
set "COOKIE_SECURE=false"
cargo run -p server
