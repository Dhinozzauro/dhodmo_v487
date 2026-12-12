@echo off
setlocal
cd /d "%~dp0"
python -X utf8 -c "import sys, tkinter, hashlib; assert sys.version_info >= (3,11)" >nul 2>&1
if errorlevel 1 (
    echo Instale o Python 3.11 ou superior com Tcl/Tk e a opcao Add Python to PATH.
    pause
    exit /b 1
)
python -X utf8 painel.py
if errorlevel 1 pause
