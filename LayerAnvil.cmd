@echo off
setlocal
cd /d "%~dp0"
if not defined LAYERANVIL_LIBRARY set "LAYERANVIL_LIBRARY=%CD%\library"
where cmake >nul 2>&1
if errorlevel 1 set "PATH=%ProgramFiles(x86)%\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;%PATH%"
cargo build --release --locked
if errorlevel 1 (
  echo Check the Rust and CMake prerequisites in README.md.
  pause
  exit /b 1
)
start "" "%CD%\target\release\layeranvil.exe" %*
