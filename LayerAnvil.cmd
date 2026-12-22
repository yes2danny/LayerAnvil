@echo off
setlocal
cd /d "%~dp0"
if exist ".venv\Scripts\python.exe" goto check
where uv >nul 2>nul
if errorlevel 1 goto python
uv venv --python 3.12 || goto error
uv pip install -r requirements.txt || goto error
goto start
:python
py -3.12 -m venv .venv || goto error
:check
".venv\Scripts\python.exe" -c "import manifold3d, numpy, trimesh" 2>nul && goto start
".venv\Scripts\python.exe" -m pip install -r requirements.txt || goto error
:start
".venv\Scripts\python.exe" -m forge.studio
if not errorlevel 1 exit /b 0
:error
echo Install Python 3.12 or uv and follow README.md for setup.
pause
exit /b 1
